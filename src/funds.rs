//! `Funds`, a QML singleton: real money. The master wallet (WalletConnect)
//! signs deposits, withdrawals and the permission of the agent key; the agent
//! key signs orders and cannot withdraw. It lives under a password and is only
//! open in memory while the app is in sight. Port of hyperV's trade.js,
//! wallet.js and views/funds.js.

use std::collections::HashMap;
use std::pin::Pin;
use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::QString;
use serde_json::{json, Value};

use crate::hlcalc::liq_price;
use crate::market::positions;
use crate::net::{now_ms, num, Res, Stop};
use crate::sign::{self, round_px, round_sz, wire, Key};
use crate::{fmt, vault, wc};

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
    }
    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qml_singleton]
        /// goes up at each change: ask for `state` again
        #[qproperty(i32, rev)]
        type Funds = super::FundsRust;
        #[qinvokable]
        fn state(self: &Funds) -> QString;
        /// what an order would be: {err} or its figures
        #[qinvokable]
        fn draft(self: &Funds, form: &QString) -> QString;
        /// "" or why not
        #[qinvokable]
        fn act(self: Pin<&mut Funds>, what: &QString, arg: &QString) -> QString;
    }
    impl cxx_qt::Threading for Funds {}
}

pub struct Net { pub name: &'static str, pub label: &'static str, api: &'static str, main: bool, chain: u64, caip: &'static str, rpc: &'static str, usdc: &'static str, bridge: Option<&'static str>, web: &'static str }
pub const NETS: [Net; 2] = [
    Net { name: "mainnet", label: "Mainnet", api: "https://api.hyperliquid.xyz", main: true, chain: 42161, caip: "eip155:42161", rpc: "https://arb1.arbitrum.io/rpc",
        usdc: "0xaf88d065e77c8cc2239327c5edb3a432268e5831", bridge: Some("0x2df1c51e09aecf9cacb7bc98cb1742757f163df7"), web: "https://app.hyperliquid.xyz/API" },
    Net { name: "testnet", label: "Testnet", api: "https://api.hyperliquid-testnet.xyz", main: false, chain: 421614, caip: "eip155:421614", rpc: "https://sepolia-rollup.arbitrum.io/rpc",
        usdc: "0x1baabb04529d43a73232b713c0fe471f7c7334d5", bridge: None, web: "https://app.hyperliquid-testnet.xyz/API" },
];
const MIN_DEPOSIT: f64 = 5.0; // less is lost
const FEE: f64 = 1.0;
const DAY: i64 = 86_400_000;
const SLIP: f64 = 0.05;
pub const PHRASE: &str = "CONFIRMO";

fn post(url: &str, body: &Value) -> Res<Value> {
    let a: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(20))).http_status_as_error(false).build().into();
    let mut r = a.post(url).send_json(body).map_err(|e| e.to_string())?;
    let (code, text) = (r.status().as_u16(), r.body_mut().with_config().limit(40 << 20).read_to_string().map_err(|e| e.to_string())?);
    serde_json::from_str(&text).map_err(|_| format!("HTTP {code}: {}", text.chars().take(200).collect::<String>()))
}
fn info(n: &Net, body: Value) -> Res<Value> { post(&format!("{}/info", n.api), &body) }
/// The reason Hyperliquid gives, word for word, if it says no
fn answer(j: Value) -> Res<Value> {
    if j["status"] != "ok" { return Err(j["response"].as_str().map_or_else(|| j.to_string(), String::from)); }
    match j["response"]["data"]["statuses"].as_array().into_iter().flatten().find_map(|s| s["error"].as_str()) { Some(e) => Err(e.into()), None => Ok(j) }
}
fn exchange(n: &Net, action: Value, nonce: u64, sig: Value) -> Res<Value> {
    // sent once: if the line breaks, it may have arrived or not
    let r = post(&format!("{}/exchange", n.api), &json!({ "action": action, "nonce": nonce, "signature": sig, "vaultAddress": null }));
    answer(r.map_err(|e| format!("{e}. No sé si llegó: mira posiciones y órdenes antes de repetir"))?)
}
fn status_text(j: &Value) -> String {
    let s = &j["response"]["data"]["statuses"][0];
    if s["filled"].is_object() { format!("llenada {} a {}", s["filled"]["totalSz"].as_str().unwrap_or("?"), s["filled"]["avgPx"].as_str().unwrap_or("?")) }
    else if s["resting"].is_object() { "en el libro, esperando".into() }
    else { match s.as_str() { Some("waitingForFill") => "esperando a llenarse", Some("waitingForTrigger") => "esperando su precio", _ => "hecho" }.into() }
}

// ── The actions, pure ───────────────────────────────────────────────────

#[derive(Clone, Default)]
pub struct Pair { pub name: String, pub asset: u64, pub dec: i32, pub max_lev: f64, pub mid: f64 }

fn line(asset: u64, buy: bool, px: f64, sz: f64, reduce: bool, t: Value) -> Res<Value> {
    Ok(json!({ "a": asset, "b": buy, "p": wire(px)?, "s": wire(sz)?, "r": reduce, "t": t }))
}
fn order(lines: Vec<Value>) -> Value { json!({ "type": "order", "orders": lines, "grouping": "na" }) }
fn market_px(p: &Pair, buy: bool) -> f64 { round_px(p.mid * if buy { 1.0 + SLIP } else { 1.0 - SLIP }, p.dec) }
fn leverage(p: &Pair, cross: bool, lev: u64) -> Value { json!({ "type": "updateLeverage", "asset": p.asset, "isCross": cross, "leverage": lev }) }
fn entry(p: &Pair, buy: bool, sz: f64, limit: Option<f64>) -> Res<Value> {
    let sz = round_sz(sz, p.dec);
    if !(sz > 0.0) { return Err("tamaño demasiado pequeño para este par".into()); }
    let px = limit.map_or_else(|| market_px(p, buy), |l| round_px(l, p.dec));
    Ok(order(vec![line(p.asset, buy, px, sz, false, json!({ "limit": { "tif": if limit.is_some() { "Gtc" } else { "Ioc" } } }))?]))
}
fn triggers(p: &Pair, long: bool, sz: f64, sl: Option<f64>, tp: Option<f64>) -> Res<Value> {
    let one = |px: f64, kind: &str| { let px = round_px(px, p.dec); line(p.asset, !long, px, round_sz(sz, p.dec), true, json!({ "trigger": { "isMarket": true, "triggerPx": wire(px)?, "tpsl": kind } })) };
    Ok(order([(sl, "sl"), (tp, "tp")].into_iter().filter_map(|(v, k)| v.map(|v| one(v, k))).collect::<Res<_>>()?))
}
fn closing(p: &Pair, szi: f64) -> Res<Value> {
    let buy = szi < 0.0;
    Ok(order(vec![line(p.asset, buy, market_px(p, buy), round_sz(szi.abs(), p.dec), true, json!({ "limit": { "tif": "Ioc" } }))?]))
}
fn cancel(p: &Pair, oids: &[u64]) -> Value { json!({ "type": "cancel", "cancels": oids.iter().map(|o| json!({ "a": p.asset, "o": o })).collect::<Vec<_>>() }) }

pub fn samples() -> Vec<Value> {
    let btc = Pair { name: "BTC".into(), asset: 0, dec: 5, max_lev: 40.0, mid: 44851.5 };
    let pepe = Pair { name: "kPEPE".into(), asset: 137, dec: 0, max_lev: 10.0, mid: 0.0026104 };
    vec![
        leverage(&btc, true, 5), entry(&btc, true, 0.0123456, None).unwrap(), triggers(&btc, true, 0.01235, Some(43000.4), Some(48000.0)).unwrap(),
        leverage(&pepe, false, 3), entry(&pepe, false, 41234.4, Some(0.00271239)).unwrap(),
        closing(&btc, -0.01235).unwrap(), closing(&pepe, 41234.0).unwrap(), cancel(&btc, &[123456789012]), triggers(&pepe, false, 41234.0, None, Some(0.002)).unwrap(),
    ]
}

fn side_error(px: Option<f64>, at: f64, long: bool, sl: bool) -> Option<String> {
    let px = px?;
    if (px < at) == (long == sl) { return None; }
    Some(format!("el {} de un {} va por {} del precio", if sl { "SL" } else { "TP" }, if long { "largo" } else { "corto" }, if long == sl { "debajo" } else { "encima" }))
}
/// "0,5", "0.5" and "1.234,5"; empty: None
pub fn number(v: &Value) -> Res<Option<f64>> {
    let t = v.as_str().unwrap_or("").trim().replace([' ', '$'], "");
    if t.is_empty() { return Ok(None); }
    let t = if t.contains(',') { t.replace('.', "").replace(',', ".") } else { t };
    t.parse::<f64>().ok().filter(|x| x.is_finite() && *x > 0.0).map(Some).ok_or_else(|| "hay un número que no entiendo".into())
}
struct Draft { p: Pair, long: bool, limit: Option<f64>, px: f64, sz: f64, lev: f64, cross: bool, sl: Option<f64>, tp: Option<f64> }
fn draft(f: &Value, p: Option<&Pair>) -> Res<Draft> {
    let p = p.ok_or("sin datos de esa moneda en esta red")?.clone();
    if !(p.mid > 0.0) { return Err("sin precio".into()); }
    let long = f["side"] != "short";
    let limit = if f["type"] == "limit" { Some(number(&f["px"])?.ok_or("falta el precio límite")?) } else { None };
    let px = limit.unwrap_or(p.mid);
    let (sl, tp) = (number(&f["sl"])?, number(&f["tp"])?);
    // "45.000" is read as 45: nothing so far from the market goes
    if [limit, sl, tp].iter().flatten().any(|v| *v < p.mid * 0.5 || *v > p.mid * 2.0) { return Err(format!("hay un precio muy lejos del mercado ({})", fmt::price(p.mid))); }
    let v = number(&f["sz"])?.ok_or("indica el tamaño")?;
    let sz = round_sz(if f["unit"] == "coin" { v } else { v / px }, p.dec);
    if sz * px < 10.0 { return Err("Hyperliquid pide 10 $ como mínimo".into()); }
    if let Some(e) = side_error(sl, px, long, true).or(side_error(tp, px, long, false)) { return Err(e); }
    let lev = num(&f["lev"]).round().max(1.0).min(p.max_lev);
    Ok(Draft { p, long, limit, px, sz, lev, cross: f["cross"] != false, sl, tp })
}

// ── What is known ───────────────────────────────────────────────────────

#[derive(Default)]
struct State {
    net: usize,
    pairs: HashMap<String, Pair>,
    acct: Value, spot: Value, orders: Vec<Value>, mode: Value,
    arb: Option<f64>,
    session: Option<Value>,
    agent: Option<Value>,
    key: Option<Key>,
    /// is it registered: (yes, valid until)
    reg: Option<(bool, Option<i64>)>,
    err: String, log: Vec<(i64, String, i32)>,
    busy: bool, uri: String, cancel: Stop,
    shown: bool,
}
type Shared = Arc<Mutex<State>>;
fn lock(s: &Shared) -> MutexGuard<'_, State> { s.lock().unwrap_or_else(|e| e.into_inner()) }
impl State {
    fn n(&self) -> &'static Net { &NETS[self.net] }
    fn agent_file(&self) -> String { format!("agente-{}.json", self.n().name) }
    fn load(&mut self) {
        self.agent = vault::load(&self.agent_file());
        self.key = None;
        (self.pairs, self.acct, self.spot, self.orders, self.mode, self.arb, self.reg, self.err) = Default::default();
    }
    fn master(&self) -> Option<String> { self.session.as_ref().and_then(|s| s["address"].as_str().map(String::from)) }
    fn user(&self) -> Option<String> { self.master().or_else(|| self.agent.as_ref().and_then(|a| a["master"].as_str().map(String::from))) }
    fn unified(&self) -> bool { self.mode == "unifiedAccount" }
    fn usdc(&self) -> Option<&Value> { self.spot["balances"].as_array()?.iter().find(|b| b["coin"] == "USDC") }
    fn avail(&self) -> Option<f64> {
        if !self.unified() { return Some(num(&self.acct["withdrawable"])).filter(|v| v.is_finite()); }
        let after = self.spot["tokenToAvailableAfterMaintenance"].as_array().into_iter().flatten().find(|x| x[0] == 0).map(|x| num(&x[1]));
        after.or_else(|| self.usdc().map(|u| (num(&u["total"]) - num(&u["hold"])).max(0.0)))
    }
    fn expiry(&self) -> Option<i64> { self.reg.and_then(|r| r.1).or_else(|| self.agent.as_ref()?["validUntil"].as_i64()) }
    /// Why a new position cannot be opened (closing always can)
    fn block(&self) -> String {
        if self.agent.is_none() { return "falta la clave de operar".into(); }
        if self.reg.is_some_and(|r| !r.0) { return "Hyperliquid no reconoce esta clave: autoriza otra".into(); }
        if let Some(e) = self.expiry() {
            let d = (e - now_ms()) / DAY;
            if e < now_ms() { return "la autorización ha caducado: renuévala".into(); }
            if d < 5 { return format!("quedan {d} días de autorización: renuévala para abrir (cerrar y cancelar sí puedes)"); }
        }
        if self.key.is_none() { return "abre la clave con tu contraseña".into(); }
        String::new()
    }
    fn say(&mut self, t: String, tone: i32) { self.log.insert(0, (now_ms(), t, tone)); self.log.truncate(30); }
    fn json(&self) -> Value {
        let n = self.n();
        let money = |v: Option<f64>| v.map_or("—".to_string(), |v| format!("{} $", fmt::number(v, 2)));
        let signed = |v: f64| json!([format!("{}{} $", if v > 0.0 { "+" } else { "" }, fmt::number(v, 2)), if v > 0.0 { 1 } else if v < 0.0 { -1 } else { 0 }]);
        let short = |a: &str| if a.len() > 12 { format!("{}…{}", &a[..6], &a[a.len() - 4..]) } else { a.into() };
        let trig = |coin: &str, kind: &str| self.orders.iter().find(|o| o["coin"] == coin && o["isTrigger"] == true && o["reduceOnly"] == true && o["orderType"].as_str().is_some_and(|t| t.starts_with(kind)));
        let agent = self.agent.as_ref().map(|a| {
            let life = self.expiry().map(|e| { let d = (e - now_ms()).max(0) / DAY; json!([if e < now_ms() { "Caducada".into() } else { format!("Caduca el {} ({d} días)", fmt::full_time(e, DAY)) }, if d < 5 { -1 } else if d < 10 { 2 } else { 0 }]) });
            json!({ "addr": short(a["address"].as_str().unwrap_or("")), "master": short(a["master"].as_str().unwrap_or("")), "open": self.key.is_some(), "imported": a["imported"],
                "reg": match self.reg { None => json!(["Comprobando…", 0]), Some((true, _)) => json!(["Registrada en Hyperliquid", 1]), Some(_) => json!(["Hyperliquid no la reconoce", -1]) }, "life": life })
        });
        let val = |k: &str| Some(num(&self.acct["marginSummary"][k])).filter(|v| v.is_finite());
        let qr = if self.uri.is_empty() { json!(null) } else {
            qrcodegen::QrCode::encode_text(&self.uri, qrcodegen::QrCodeEcc::Medium).map_or(json!(null), |q| json!((0..q.size()).map(|y| (0..q.size()).map(|x| if q.get_module(x, y) { '1' } else { '0' }).collect::<String>()).collect::<Vec<_>>()))
        };
        let spot_free = self.usdc().map(|u| (num(&u["total"]) - num(&u["hold"])).max(0.0));
        json!({
            "net": n.name, "label": n.label, "main": n.main, "web": n.web, "busy": self.busy, "err": self.err, "uri": self.uri, "qr": qr,
            "master": self.master().map(|a| json!({ "addr": short(&a), "full": a, "name": self.session.as_ref().unwrap()["name"] })),
            "agent": agent, "block": self.block(), "user": self.user().map(|u| short(&u)), "unified": self.unified(), "canDeposit": n.bridge.is_some(),
            "stats": [["Valor de la cuenta", money(val("accountValue"))], [if self.unified() { "Disponible (unificada)" } else { "Disponible" }, money(self.avail())], ["Margen usado", money(val("totalMarginUsed"))],
                ["USDC en spot", money(self.usdc().map(|u| num(&u["total"])))], ["USDC en Arbitrum", money(self.arb)], ["Cuenta", if self.mode.is_null() { "—" } else if self.unified() { "Unificada" } else { "Normal" }.to_string()]],
            "limits": { "deposit": self.arb, "withdraw": self.avail(), "toPerp": spot_free, "toSpot": self.avail() },
            "pos": positions(&self.acct).iter().map(|p| json!({ "n": p.coin, "long": p.szi > 0.0, "lev": format!("{}x{}", p.lev, if p.cross { "" } else { " aislado" }), "size": wire(p.szi.abs()).unwrap_or_default(), "v": money(Some(p.value)), "margin": money(Some(p.margin)),
                "in": fmt::price(p.entry), "mark": self.pairs.get(&p.coin).map_or("—".into(), |q| fmt::price(q.mid)), "liq": fmt::price(p.liq), "pnl": signed(p.upnl), "roe": json!([format!("{}{} %", if p.roe > 0.0 { "+" } else { "" }, fmt::number(p.roe * 100.0, 1)), if p.roe >= 0.0 { 1 } else { -1 }]),
                "sl": trig(&p.coin, "Stop").and_then(|o| o["triggerPx"].as_str()).unwrap_or(""), "tp": trig(&p.coin, "Take").and_then(|o| o["triggerPx"].as_str()).unwrap_or("") })).collect::<Vec<_>>(),
            "orders": self.orders.iter().map(|o| json!({ "n": o["coin"], "oid": o["oid"], "buy": o["side"] == "B", "sz": o["sz"], "t": o["timestamp"].as_i64().map_or(String::new(), |t| fmt::full_time(t, 1)),
                "kind": match o["orderType"].as_str().unwrap_or("") { "Limit" => "Límite", t if t.starts_with("Stop") => "Stop loss", t if t.starts_with("Take") => "Take profit", t => t },
                "px": fmt::price(num(if o["isTrigger"] == true { &o["triggerPx"] } else { &o["limitPx"] })) })).collect::<Vec<_>>(),
            "log": self.log.iter().map(|(t, s, k)| json!([fmt::full_time(*t, 1).split(' ').next_back(), s, k])).collect::<Vec<_>>(),
        })
    }
}

fn read_pairs(n: &Net) -> Res<HashMap<String, Pair>> {
    let r = info(n, json!({ "type": "metaAndAssetCtxs" }))?;
    let (u, c) = (r[0]["universe"].as_array().ok_or("respuesta rara")?, r[1].as_array().ok_or("respuesta rara")?);
    Ok(u.iter().zip(c).enumerate().filter(|(_, (u, _))| u["isDelisted"] != true).map(|(i, (u, c))| {
        let name = u["name"].as_str().unwrap_or("").to_string();
        let mid = Some(num(&c["midPx"])).filter(|v| v.is_finite()).unwrap_or(num(&c["markPx"]));
        (name.clone(), Pair { name, asset: i as u64, dec: u["szDecimals"].as_i64().unwrap_or(0) as i32, max_lev: num(&u["maxLeverage"]), mid })
    }).collect())
}
fn usdc_in_arbitrum(n: &Net, a: &str) -> Res<f64> {
    let data = format!("0x70a08231{:0>64}", a.trim_start_matches("0x"));
    let r = post(n.rpc, &json!({ "jsonrpc": "2.0", "id": 1, "method": "eth_call", "params": [{ "to": n.usdc, "data": data }, "latest"] }))?;
    let h = r["result"].as_str().ok_or("sin saldo")?.trim_start_matches("0x").trim_start_matches('0');
    u128::from_str_radix(if h.is_empty() { "0" } else { h }, 16).map(|v| v as f64 / 1e6).map_err(|e| e.to_string())
}
fn registration(n: &Net, master: &str, agent: &str) -> Res<(bool, Option<i64>)> {
    let r = info(n, json!({ "type": "extraAgents", "user": master }))?;
    let e = r.as_array().ok_or("respuesta rara")?.iter().find(|a| a["address"].as_str().is_some_and(|a| a.eq_ignore_ascii_case(agent)));
    Ok((e.is_some(), e.and_then(|e| e["validUntil"].as_i64())))
}
fn refresh(s: &Shared, turn: u32) {
    let (i, user, master, agent, ask_mode, ask_reg) = { let g = lock(s); (g.net, g.user(), g.master(), g.agent.clone(), g.mode.is_null(), g.reg.is_none() || turn % 60 == 0) };
    let n = &NETS[i];
    let pairs = read_pairs(n);
    let mut got = None;
    if let Some(u) = &user {
        let q = |t: &str| info(n, json!({ "type": t, "user": u }));
        got = Some((q("clearinghouseState"), q("spotClearinghouseState"), q("frontendOpenOrders"), ask_mode.then(|| q("userAbstraction"))));
    }
    let arb = master.filter(|_| turn % 6 == 0).map(|m| usdc_in_arbitrum(n, &m));
    let reg = agent.filter(|_| ask_reg).map(|a| registration(n, a["master"].as_str().unwrap_or(""), a["address"].as_str().unwrap_or("")));
    let mut g = lock(s);
    if g.net != i || g.user() != user { return; }
    g.err.clear();
    match pairs { Ok(p) => g.pairs = p, Err(e) => g.err = e }
    if let Some((a, sp, o, m)) = got {
        match a { Ok(a) => g.acct = a, Err(e) => g.err = e }
        if let Ok(v) = sp { g.spot = v; }
        if let Ok(v) = o { g.orders = v.as_array().cloned().unwrap_or_default(); }
        if let Some(Ok(m)) = m { g.mode = m; }
    }
    if let Some(Ok(v)) = arb { g.arb = Some(v); }
    if let Some(Ok(r)) = reg { g.reg = Some(r); }
}

// ── Orders ──────────────────────────────────────────────────────────────

struct Desk { n: &'static Net, key: Key }
impl Desk {
    fn send(&self, action: Value) -> Res<Value> {
        // never the same nonce twice
        static LAST: Mutex<u64> = Mutex::new(0);
        let nonce = { let mut l = LAST.lock().unwrap(); *l = (now_ms() as u64).max(*l + 1); *l };
        let sig = sign::sign_l1(&self.key, &action, nonce, self.n.main)?;
        exchange(self.n, action, nonce, sig)
    }
    fn fresh(&self, coin: &str) -> Res<Pair> { read_pairs(self.n)?.remove(coin).ok_or_else(|| format!("{coin} no está en {}", self.n.label)) }
    fn open(&self, d: &Draft, say: &dyn Fn(String)) -> Res<String> {
        let mut p = self.fresh(&d.p.name)?;
        if d.limit.is_none() && (p.mid / d.px - 1.0).abs() > 0.02 { return Err(format!("el precio se ha movido a {}: revisa la orden", fmt::price(p.mid))); }
        if p.asset != d.p.asset || p.dec != d.p.dec { p = d.p.clone(); }
        say(format!("apalancamiento {}x…", d.lev));
        self.send(leverage(&p, d.cross, d.lev as u64))?;
        say(format!("{} {} {}…", if d.long { "largo" } else { "corto" }, wire(d.sz)?, p.name));
        let r = self.send(entry(&p, d.long, d.sz, d.limit)?)?;
        let done = status_text(&r);
        if d.sl.is_none() && d.tp.is_none() { return Ok(done); }
        let Some(f) = Some(num(&r["response"]["data"]["statuses"][0]["filled"]["totalSz"])).filter(|f| *f > 0.0) else {
            return Ok(format!("{done}. SL y TP sin poner: añádelos cuando se llene"));
        };
        say("poniendo SL y TP…".into());
        self.send(triggers(&p, d.long, f, d.sl, d.tp)?).map(|_| format!("{done}, con SL/TP")).map_err(|e| format!("{done}, pero la posición está ABIERTA SIN SL/TP: {e}"))
    }
    /// The new ones first and then the old ones away: never without protection
    fn protect(&self, coin: &str, szi: f64, old: &[u64], sl: Option<f64>, tp: Option<f64>) -> Res<String> {
        let p = self.fresh(coin)?;
        if let Some(e) = side_error(sl, p.mid, szi > 0.0, true).or(side_error(tp, p.mid, szi > 0.0, false)) { return Err(e); }
        if [sl, tp].iter().flatten().any(|v| *v < p.mid * 0.5 || *v > p.mid * 2.0) { return Err("hay un precio muy lejos del mercado".into()); }
        if sl.is_some() || tp.is_some() { self.send(triggers(&p, szi > 0.0, szi.abs(), sl, tp)?)?; }
        if !old.is_empty() { self.send(cancel(&p, old)).map_err(|e| format!("los nuevos están puestos, pero los antiguos siguen: {e}"))?; }
        Ok(if sl.is_some() || tp.is_some() { "puestos" } else { "quitados" }.into())
    }
}

/// With a key nobody knows, on testnet: Hyperliquid answers which address it
/// reads in the signature. If it is ours, action and signature are well made.
pub fn order_test() {
    let (n, key) = (&NETS[1], sign::new_key());
    let me = sign::address(&key).unwrap();
    let go = || -> Res<()> {
        let p = Desk { n, key }.fresh("BTC")?;
        for (what, a) in [("orden", entry(&p, true, 0.001, None)?), ("límite", entry(&p, false, 0.001, Some(p.mid * 1.2))?), ("SL/TP", triggers(&p, true, 0.001, Some(p.mid * 0.9), Some(p.mid * 1.1))?), ("apalancamiento", leverage(&p, true, 3)), ("cancelar", cancel(&p, &[1]))] {
            let e = Desk { n, key }.send(a).err().unwrap_or("¡aceptada!".into());
            println!("{what}: {} — {e}", if e.to_lowercase().contains(&me) { "firma bien leída" } else { "MAL" });
        }
        Ok(())
    };
    if let Err(e) = go() { println!("ERROR {e}"); }
}

// ── The object ──────────────────────────────────────────────────────────

pub struct FundsRust { rev: i32, s: Shared, stop: Option<Stop>, turn: Arc<AtomicI32> }
impl Default for FundsRust {
    fn default() -> Self {
        let mut s = State { net: 1, session: vault::load("wallet.json").filter(|s| s["expiry"].as_i64().is_some_and(|e| e > now_ms() / 1000)), ..Default::default() };
        s.load();
        FundsRust { rev: 0, s: Arc::new(Mutex::new(s)), stop: None, turn: Default::default() }
    }
}
type Qt = cxx_qt::CxxQtThread<qobject::Funds>;
fn bump(qt: &Qt) { let _ = qt.queue(|m| { let r = m.rust().rev; m.set_rev(r.wrapping_add(1)); }); }

impl qobject::Funds {
    fn state(&self) -> QString { QString::from(&lock(&self.rust().s).json().to_string()) }
    fn draft(&self, form: &QString) -> QString {
        let f: Value = serde_json::from_str(&form.to_string()).unwrap_or(Value::Null);
        let g = lock(&self.rust().s);
        let p = g.pairs.get(f["coin"].as_str().unwrap_or(""));
        let base = json!({ "mid": p.map_or("—".into(), |p| fmt::price(p.mid)), "max": p.map_or(50.0, |p| p.max_lev) });
        let mut v = match draft(&f, p) {
            Err(e) => json!({ "err": e }),
            Ok(d) => {
                let ntl = d.sz * d.px;
                let margin = ntl / d.lev;
                json!({ "size": format!("{} {}", wire(d.sz).unwrap_or_default(), d.p.name), "ntl": format!("{} $", fmt::number(ntl, 2)), "margin": format!("{} $", fmt::number(margin, 2)), "lev": format!("{}x {}", d.lev, if d.cross { "cruzado" } else { "aislado" }),
                    "liq": liq_price(d.px, d.lev, d.p.max_lev, d.long).map_or("—".into(), fmt::price), "px": fmt::price(d.px), "limit": d.limit.is_some(), "long": d.long,
                    "sl": d.sl.map_or("—".into(), fmt::price), "tp": d.tp.map_or("—".into(), fmt::price), "warn": if g.avail().is_some_and(|a| margin > a) { "El margen supera lo que tienes disponible" } else { "" } })
            }
        };
        for (k, x) in base.as_object().unwrap() { v[k] = x.clone(); }
        QString::from(&v.to_string())
    }

    /// One thing at a time, apart; its end goes to the log
    fn run(self: Pin<&mut Self>, label: &str, job: impl FnOnce(&Shared, &dyn Fn(String)) -> Res<String> + Send + 'static) -> String {
        let (s, qt, label) = (self.rust().s.clone(), self.qt_thread(), label.to_string());
        { let mut g = lock(&s); if g.busy { return "espera: hay otra cosa en marcha".into(); } g.busy = true; g.cancel = Default::default(); }
        bump(&qt);
        std::thread::spawn(move || {
            let say = |t: String| { lock(&s).say(t, 0); bump(&qt); };
            let r = job(&s, &say);
            { let mut g = lock(&s); g.busy = false; g.uri.clear(); match r { Ok(t) => g.say(format!("{label}: {t}"), 1), Err(e) => g.say(format!("{label}: {e}"), -1) } }
            bump(&qt);
            std::thread::sleep(Duration::from_millis(800));
            refresh(&s, 6);
            bump(&qt);
        });
        String::new()
    }

    fn act(mut self: Pin<&mut Self>, what: &QString, arg: &QString) -> QString {
        let a: Value = serde_json::from_str(&arg.to_string()).unwrap_or(Value::Null);
        let text = |k: &str| a[k].as_str().unwrap_or("").to_string();
        let s = self.rust().s.clone();
        let (n, session, agent, key) = { let g = lock(&s); (g.n(), g.session.clone(), g.agent.clone(), g.key) };
        let need_key = || "abre la clave con tu contraseña".to_string();
        let r: String = match what.to_string().as_str() {
            "show" => {
                let on = a == true;
                lock(&s).shown = on;
                if on && self.rust().stop.is_none() {
                    let stop: Stop = Default::default();
                    self.as_mut().rust_mut().stop = Some(stop.clone());
                    let (s, qt, turn) = (s.clone(), self.qt_thread(), self.rust().turn.clone());
                    std::thread::spawn(move || while !stop.load(Ordering::Relaxed) {
                        refresh(&s, turn.fetch_add(1, Ordering::Relaxed) as u32);
                        bump(&qt);
                        crate::net::wait(&stop, 5000);
                    });
                } else if !on { if let Some(p) = self.as_mut().rust_mut().stop.take() { p.store(true, Ordering::Relaxed); } }
                String::new()
            }
            // out of sight: the key is closed (a job going on has its own copy)
            "pause" => { if let Some(p) = self.as_mut().rust_mut().stop.take() { p.store(true, Ordering::Relaxed); } lock(&s).key = None; String::new() }
            "net" => { let mut g = lock(&s); if g.busy { "espera: hay otra cosa en marcha".into() } else { g.net = usize::from(a != "mainnet"); g.load(); self.rust().turn.store(0, Ordering::Relaxed); String::new() } }
            "cancel" => { lock(&s).cancel.store(true, Ordering::Relaxed); String::new() }
            "unlock" => match agent.as_ref().ok_or("no hay clave".to_string()).and_then(|v| vault::unlock(&v["key"], &text("pass"))) { Ok(k) => { lock(&s).key = Some(k); String::new() } Err(e) => e },
            "lock" => { lock(&s).key = None; String::new() }
            "import" => (|| -> Res<()> {
                let k: Key = sign::unhex(text("key").trim())?.try_into().map_err(|_| "la clave son 64 cifras hexadecimales")?;
                let (addr, m) = (sign::address(&k)?, text("master").trim().to_lowercase());
                if sign::unhex(&m).map_or(0, |b| b.len()) != 20 { return Err("la dirección de tu cuenta no es válida".into()); }
                if addr == m { return Err("esa es la clave de tu cuenta principal, no una de API: no la pongas aquí".into()); }
                let v = json!({ "address": addr, "master": m, "key": vault::lock(&k, &text("pass"))?, "imported": true, "created": now_ms(), "validUntil": null });
                let mut g = lock(&s);
                vault::save(&g.agent_file(), &v)?;
                (g.agent, g.key, g.reg) = (Some(v), Some(k), None);
                g.say("clave de API guardada".into(), 1);
                Ok(())
            })().err().unwrap_or_default(),
            "forget" => { let mut g = lock(&s); vault::forget(&g.agent_file()); (g.agent, g.key, g.reg) = (None, None, None); g.say("clave borrada de este teléfono (en Hyperliquid sigue autorizada)".into(), 0); String::new() }
            "connect" => {
                let qt = self.qt_thread();
                self.as_mut().run("Wallet", move |s, _| {
                    let stop = lock(s).cancel.clone();
                    let v = wc::pair(n.caip, &stop, |u| { lock(s).uri = u; bump(&qt); })?;
                    vault::save("wallet.json", &v)?;
                    lock(s).session = Some(v);
                    Ok("conectada".into())
                })
            }
            "disconnect" => { { let mut g = lock(&s); g.session = None; g.arb = None; } vault::forget("wallet.json"); if let Some(v) = session { std::thread::spawn(move || wc::bye(&v)); } String::new() }
            "authorize" | "deposit" | "withdraw" | "toPerp" | "toSpot" => {
                let Some(ses) = session else { return QString::from("conecta antes tu wallet") };
                let me = ses["address"].as_str().unwrap_or("").to_string();
                let base = json!({ "signatureChainId": format!("0x{:x}", n.chain), "hyperliquidChain": n.label });
                let kind = what.to_string();
                if kind == "authorize" {
                    let pass = text("pass");
                    if pass.chars().count() < 6 { return QString::from("la contraseña necesita 6 caracteres o más"); }
                    self.as_mut().run("Clave de operar", move |s, say| {
                        let k = sign::new_key();
                        let (addr, t) = (sign::address(&k)?, now_ms());
                        let until = t + 180 * DAY;
                        let boxed = vault::lock(&k, &pass)?;
                        let mut act = json!({ "type": "approveAgent" });
                        for (x, v) in base.as_object().unwrap() { act[x] = v.clone(); }
                        (act["agentAddress"], act["agentName"], act["nonce"]) = (json!(addr), json!(format!("hyperv valid_until {until}")), json!(t));
                        say("firma la autorización en tu wallet…".into());
                        let stop = lock(s).cancel.clone(); // apart: the lock must not last while the wallet thinks
                        master_action(n, &ses, act, t as u64, &stop)?;
                        let v = json!({ "address": addr, "master": me, "key": boxed, "imported": false, "created": t, "validUntil": until });
                        let mut g = lock(s);
                        vault::save(&g.agent_file(), &v)?;
                        (g.agent, g.key, g.reg) = (Some(v), Some(k), None);
                        Ok(format!("autorizada hasta el {}", fmt::full_time(until, DAY)))
                    })
                } else {
                    let (min, max) = { let g = lock(&s); match kind.as_str() { "deposit" => (MIN_DEPOSIT, g.arb), "withdraw" => (FEE + 0.01, g.avail()), "toPerp" => (0.01, g.usdc().map(|u| num(&u["total"]) - num(&u["hold"]))), _ => (0.01, g.avail()) } };
                    let v = match number(&a["amount"]) { Ok(Some(v)) => (v * 100.0).floor() / 100.0, Ok(None) => return QString::from("indica la cantidad"), Err(e) => return QString::from(&e) };
                    if v < min { return QString::from(&format!("el mínimo son {} USDC", fmt::number(min, 2))); }
                    if max.is_some_and(|m| v > m + 1e-9) { return QString::from("no tienes tanto disponible"); }
                    let label = match kind.as_str() { "deposit" => "Depósito", "withdraw" => "Retirada", _ => "Traspaso" };
                    self.as_mut().run(label, move |s, say| {
                        say(format!("firma en tu wallet: {} USDC…", fmt::number(v, 2)));
                        let (stop, t) = (lock(s).cancel.clone(), now_ms() as u64);
                        if kind == "deposit" {
                            let to = n.bridge.ok_or("en testnet se usa el grifo de Hyperliquid")?;
                            let data = format!("0xa9059cbb{:0>64}{:0>64x}", &to[2..], (v * 1e6).round() as u128);
                            wc::request(&ses, n.caip, "eth_sendTransaction", json!([{ "from": me, "to": n.usdc, "data": data, "value": "0x0" }]), &stop)?;
                            return Ok(format!("{} USDC enviados, llegan en 1 minuto", fmt::number(v, 2)));
                        }
                        let mut act = json!({ "type": if kind == "withdraw" { "withdraw3" } else { "usdClassTransfer" } });
                        for (x, v) in base.as_object().unwrap() { act[x] = v.clone(); }
                        act["amount"] = json!(wire(v)?);
                        if kind == "withdraw" { act["destination"] = json!(me); act["time"] = json!(t); } else { act["toPerp"] = json!(kind == "toPerp"); act["nonce"] = json!(t); }
                        master_action(n, &ses, act, t, &stop)?;
                        Ok(if kind == "withdraw" { format!("pedida: llegan {} USDC en unos 5 minutos", fmt::number(v - FEE, 2)) } else { format!("{} USDC a {}", fmt::number(v, 2), if kind == "toPerp" { "perpetuos" } else { "spot" }) })
                    })
                }
            }
            "order" => {
                let d = { let g = lock(&s); let b = g.block(); if !b.is_empty() { return QString::from(&b); } draft(&a, g.pairs.get(a["coin"].as_str().unwrap_or(""))) };
                let d = match d { Ok(d) => d, Err(e) => return QString::from(&e) };
                if n.main && text("confirm").trim() != PHRASE { return QString::from(&format!("escribe {PHRASE} para enviar una orden real")); }
                let Some(key) = key else { return QString::from(&need_key()) };
                self.as_mut().run(&format!("Orden {}", d.p.name), move |_, say| Desk { n, key }.open(&d, say))
            }
            "close" | "protect" => {
                let Some(key) = key else { return QString::from(&need_key()) };
                let coin = text("coin");
                let (sl, tp) = match (number(&a["sl"]), number(&a["tp"])) { (Ok(a), Ok(b)) => (a, b), (Err(e), _) | (_, Err(e)) => return QString::from(&e) };
                let shut = what.to_string() == "close";
                self.as_mut().run(&format!("{} {coin}", if shut { "Cierre" } else { "SL/TP" }), move |s, _| {
                    // the size of now, not that of the screen
                    let user = lock(s).agent.as_ref().and_then(|a| a["master"].as_str().map(String::from)).ok_or("no hay clave")?;
                    let st = info(n, json!({ "type": "clearinghouseState", "user": user }))?;
                    let szi = positions(&st).iter().find(|p| p.coin == coin).map(|p| p.szi).ok_or("esa posición ya no está")?;
                    let desk = Desk { n, key };
                    if shut { return desk.send(closing(&desk.fresh(&coin)?, szi)?).map(|r| status_text(&r)); }
                    let o = info(n, json!({ "type": "frontendOpenOrders", "user": user }))?;
                    let old: Vec<u64> = o.as_array().into_iter().flatten().filter(|o| o["coin"] == coin.as_str() && o["isTrigger"] == true && o["reduceOnly"] == true).filter_map(|o| o["oid"].as_u64()).collect();
                    desk.protect(&coin, szi, &old, sl, tp)
                })
            }
            "cancelOrder" => {
                let (Some(key), Some(oid)) = (key, a["oid"].as_u64()) else { return QString::from(&need_key()) };
                let coin = text("coin");
                self.as_mut().run(&format!("Orden {coin}"), move |_, _| { let d = Desk { n, key }; let p = d.fresh(&coin)?; d.send(cancel(&p, &[oid])).map(|_| "cancelada".into()) })
            }
            w => format!("¿{w}?"),
        };
        let v = self.rust().rev;
        self.set_rev(v.wrapping_add(1));
        QString::from(&r)
    }
}
pub fn master_action(n: &Net, session: &Value, action: Value, nonce: u64, stop: &Stop) -> Res<Value> {
    let td = sign::user_typed(&action)?;
    let sig = wc::request(session, n.caip, "eth_signTypedData_v4", json!([session["address"], td.to_string()]), stop)?;
    exchange(n, action, nonce, sign::split(sig.as_str().ok_or("la wallet no ha dado una firma")?)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn btc() -> Pair { Pair { name: "BTC".into(), asset: 0, dec: 5, max_lev: 40.0, mid: 45000.0 } }
    #[test]
    fn drafts() {
        let d = |v: Value| draft(&v, Some(&btc())).map(|d| (d.sz, d.lev, d.limit)).map_err(|e| e.split(' ').take(4).collect::<Vec<_>>().join(" "));
        assert_eq!(d(json!({ "sz": "450", "lev": 5 })), Ok((0.01, 5.0, None)));
        assert_eq!(d(json!({ "sz": "0,02", "unit": "coin", "lev": 90, "type": "limit", "px": "44.000,5" })), Ok((0.02, 40.0, Some(44000.5))));
        assert_eq!(d(json!({ "sz": "100", "lev": 5, "type": "limit", "px": "45.000" })), Err("hay un precio muy".into()));
        assert_eq!(d(json!({ "sz": "100", "lev": 5, "sl": "46000" })), Err("el SL de un".into()));
        assert_eq!(d(json!({ "sz": "100", "lev": 5, "side": "short", "sl": "46000", "tp": "44000" })), Ok((0.00222, 5.0, None)));
        assert_eq!(d(json!({ "sz": "5", "lev": 5 })), Err("Hyperliquid pide 10 $".into()));
        assert_eq!(d(json!({ "sz": "abc", "lev": 5 })), Err("hay un número que".into()));
    }
}
