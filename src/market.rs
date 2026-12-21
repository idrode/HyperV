//! `Market`, a QML singleton: everything Hyperliquid's views show. Port of
//! hyperV's app/hl/store.js. The data lives in `Store`, filled by a few
//! threads while the app is in sight; views.rs turns it into JSON for QML,
//! which asks again each time `rev` changes.
//!   ctx     prices, funding and open interest of every perpetual, every 5 s
//!           (60 s if no market view is shown)
//!   seed    past open interest from the user's own server, if there is one;
//!           kept on disk, so only what is new is asked for
//!   whales  the positions of the 100 richest accounts (views that use them)
//!   coin    candles, funding and trades of the coin chosen
//!   wallet  the account followed

use std::collections::{HashMap, HashSet, VecDeque};
use std::io::{Read, Write};
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::QString;
use serde_json::{json, Value};

use crate::calc::Bar;
use crate::hlcalc as c;
use crate::net::{self, now_ms, num, Res, Stop};
use crate::views;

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
        /// goes up each time there is something new to show
        #[qproperty(i32, rev)]
        type Market = super::MarketRust;

        /// what a view shows, as JSON
        #[qinvokable]
        fn view(self: &Market, name: &QString, args: &QString) -> QString;
        /// start | pause | show VIEW | select COIN | interval IV | server URL | follow ADDRESS
        #[qinvokable]
        fn act(self: Pin<&mut Market>, what: &QString, arg: &QString);
    }
    impl cxx_qt::Threading for Market {}
}
type Qt = cxx_qt::CxxQtThread<qobject::Market>;

pub const M5: i64 = 300_000;
pub const H1: i64 = 3_600_000;
pub const H4: i64 = 4 * H1;
pub const D1: i64 = 24 * H1;
const FAST: i64 = 75 * 60_000;
const SLOW: i64 = 73 * H1;

#[derive(Clone, Copy, Default, Debug)]
pub struct Ctx { pub mark: f64, pub oracle: f64, pub funding: f64, pub oi: f64, pub premium: f64, pub vol: f64, pub prev: f64 }
/// A moment of a coin; vol and prem are NaN if they came from the server
#[derive(Clone, Copy, Debug)]
pub struct Dot { pub t: i64, pub mark: f64, pub oi: f64, pub vol: f64, pub prem: f64 }

/// The point `win` ago; None if there is none near enough (a hole in the data)
fn point_at(v: impl IntoIterator<Item = Dot>, win: i64, now: i64) -> Option<Dot> {
    let target = now - win;
    v.into_iter().find(|p| p.t >= target).filter(|p| p.t <= target + win / 4)
}

pub struct Pair {
    pub name: String, pub sz_dec: i32, pub max_lev: f64, pub asset: usize, pub ctx: Ctx, pub mid: f64,
    pub hist: VecDeque<Dot>,         // every 5 s, 75 min
    pub slow: VecDeque<Dot>,         // every minute, 3 days
    from: i64,                       // the server's data is here since then
    gap: Option<i64>,                // and something is missing after this
}
fn pct(a: f64, b: f64) -> Option<f64> { (b > 0.0 && a.is_finite()).then(|| (a / b - 1.0) * 100.0) }
impl Pair {
    pub fn new(name: &str) -> Pair {
        Pair { name: name.into(), sz_dec: 0, max_lev: 0.0, asset: 0, ctx: Ctx::default(), mid: 0.0, hist: VecDeque::new(), slow: VecDeque::new(), from: i64::MAX, gap: None }
    }
    pub fn oi_usd(&self) -> f64 { self.ctx.oi * self.ctx.mark }
    pub fn chg(&self) -> Option<f64> { pct(self.mid, self.ctx.prev) }
    pub fn apr(&self) -> f64 { self.ctx.funding * 24.0 * 365.0 * 100.0 }
    pub fn prem(&self) -> Option<f64> {
        if self.ctx.premium.is_finite() { Some(self.ctx.premium * 1e4) } else { pct(self.ctx.mark, self.ctx.oracle).map(|p| p * 100.0) }
    }
    pub fn oi_pct(&self, win: i64, now: i64) -> Option<f64> { pct(self.hist.back()?.oi, point_at(self.hist.iter().copied(), win, now)?.oi) }
    pub fn px_pct(&self, win: i64, now: i64) -> Option<f64> { pct(self.hist.back()?.mark, point_at(self.hist.iter().copied(), win, now)?.mark) }
    fn slow_at(&self, win: i64, now: i64) -> Option<(Dot, Dot)> { Some((point_at(self.slow.iter().copied(), win, now)?, *self.slow.back()?)) }
    /// Open interest that came in (or out), in dollars
    pub fn oi_flow(&self, win: i64, now: i64) -> Option<f64> { self.slow_at(win, now).filter(|(o, c)| o.oi > 0.0 && c.mark > 0.0).map(|(o, c)| (c.oi - o.oi) * c.mark) }
    pub fn oi_pct_slow(&self, win: i64, now: i64) -> Option<f64> { self.slow_at(win, now).and_then(|(o, c)| pct(c.oi, o.oi)) }
    /// Volume of the window against the usual one of the day
    pub fn vol_ratio(&self, win: i64, now: i64) -> Option<f64> {
        let (o, c) = self.slow_at(win, now)?;
        let f = win as f64 / D1 as f64;
        (o.vol.is_finite() && c.vol > 0.0).then(|| (c.vol - o.vol + o.vol * f).max(0.0) / (c.vol * f))
    }
    pub fn prem_mean(&self, win: i64, now: i64) -> Option<f64> {
        let o = point_at(self.slow.iter().copied(), win, now)?;
        let v: Vec<f64> = self.slow.iter().filter(|p| p.t >= o.t && p.prem.is_finite()).map(|p| p.prem).collect();
        (!v.is_empty()).then(|| v.iter().sum::<f64>() / v.len() as f64)
    }
    pub fn push(&mut self, t: i64) {
        if let Some(l) = self.hist.back().or(self.slow.back()).filter(|l| t - l.t > 130_000) {
            self.gap.get_or_insert(l.t);
        }
        let d = Dot { t, mark: self.ctx.mark, oi: self.ctx.oi, vol: self.ctx.vol, prem: self.prem().unwrap_or(f64::NAN) };
        self.hist.push_back(d);
        if self.slow.back().is_none_or(|l| t - l.t >= 60_000) { self.slow.push_back(d); }
        self.trim(t);
    }
    fn trim(&mut self, now: i64) {
        while self.hist.front().is_some_and(|p| p.t < now - FAST) { self.hist.pop_front(); }
        let keep = if self.from == i64::MAX { 25 * H1 } else { SLOW };
        while self.slow.front().is_some_and(|p| p.t < now - keep) { self.slow.pop_front(); }
    }
    /// What the server knows goes in among what was seen live
    pub fn seed(&mut self, rows: &[Dot], now: i64) {
        let mix = |have: &VecDeque<Dot>, step: i64, since: i64| {
            let mut all: Vec<Dot> = rows.iter().filter(|r| r.t >= since).chain(have.iter()).copied().collect();
            all.sort_by_key(|d| d.t);
            let mut out: VecDeque<Dot> = VecDeque::with_capacity(all.len());
            for d in all {
                match out.back_mut() {
                    Some(l) if d.t - l.t < step => if !l.vol.is_finite() && d.vol.is_finite() { *l = d },
                    _ => out.push_back(d),
                }
            }
            out
        };
        self.hist = mix(&self.hist, 4000, now - FAST);
        self.slow = mix(&self.slow, 60_000, now - SLOW);
        self.trim(now);
    }
}

#[derive(Clone, Debug)]
pub struct Position { pub coin: String, pub szi: f64, pub entry: f64, pub value: f64, pub upnl: f64, pub roe: f64, pub lev: f64, pub cross: bool, pub liq: f64, pub funding: f64, pub margin: f64 }
pub fn positions(st: &Value) -> Vec<Position> {
    st["assetPositions"].as_array().into_iter().flatten().map(|a| &a["position"]).map(|p| Position {
        coin: p["coin"].as_str().unwrap_or("").into(), szi: num(&p["szi"]), entry: num(&p["entryPx"]), value: num(&p["positionValue"]), upnl: num(&p["unrealizedPnl"]),
        roe: num(&p["returnOnEquity"]), lev: num(&p["leverage"]["value"]), cross: p["leverage"]["type"] == "cross", liq: num(&p["liquidationPx"]),
        funding: num(&p["cumFunding"]["sinceOpen"]), margin: num(&p["marginUsed"]),
    }).filter(|p| p.szi != 0.0 && p.szi.is_finite()).collect()
}
pub struct Whale { pub addr: String, pub value: f64, pub pos: Vec<Position> }
#[derive(Default)]
pub struct Extra { pub coin: String, pub interval: String, pub candles: Vec<Bar>, pub funding: Vec<(i64, f64)>, pub error: String }
#[derive(Default)]
pub struct Cvd { pub coin: String, pub cum: f64, pub hist: VecDeque<(i64, f64)>, pub since: i64, pub server: bool }
#[derive(Default)]
pub struct Followed { pub addr: String, pub state: Value, pub spot: Value, pub fills: Vec<Value>, pub moves: Vec<Value>, pub error: String }

#[derive(Default)]
pub struct Store {
    pub pairs: Vec<Pair>,
    index: HashMap<String, usize>,
    pub at: i64,
    pub error: String,
    pub view: String,
    pub server: String,
    pub served: HashSet<String>,
    pub server_note: String,
    pub whales: Vec<Whale>,
    pub whale_note: String,
    pub sel: String,
    pub interval: String,
    pub extra: Extra,
    pub cvd: Cvd,
    pub wallet: Followed,
}
impl Store {
    pub fn pair(&self, name: &str) -> Option<&Pair> { self.index.get(name).map(|i| &self.pairs[*i]) }
    pub fn pair_mut(&mut self, name: &str) -> &mut Pair {
        let i = *self.index.entry(name.into()).or_insert_with(|| { self.pairs.push(Pair::new(name)); self.pairs.len() - 1 });
        &mut self.pairs[i]
    }
    /// An answer to metaAndAssetCtxs
    pub fn take_ctx(&mut self, r: &Value, t: i64) -> Res<()> {
        let (names, ctxs) = (r[0]["universe"].as_array().ok_or("respuesta rara")?, r[1].as_array().ok_or("respuesta rara")?);
        for (i, (u, x)) in names.iter().zip(ctxs).enumerate() {
            let mark = num(&x["markPx"]);
            if u["isDelisted"] == true || !(mark > 0.0) { continue; }
            let p = self.pair_mut(u["name"].as_str().unwrap_or(""));
            p.asset = i;
            p.sz_dec = u["szDecimals"].as_i64().unwrap_or(0) as i32;
            p.max_lev = num(&u["maxLeverage"]);
            p.ctx = Ctx { mark, oracle: num(&x["oraclePx"]), funding: num(&x["funding"]), oi: num(&x["openInterest"]), premium: num(&x["premium"]), vol: num(&x["dayNtlVlm"]), prev: num(&x["prevDayPx"]) };
            let mid = num(&x["midPx"]);
            p.mid = if mid > 0.0 { mid } else { mark };
            p.push(t);
        }
        self.at = t;
        self.error.clear();
        Ok(())
    }
    pub fn whale_split(&self, coin: &str) -> Option<(f64, f64)> {
        let mut r = None;
        for p in self.whales.iter().flat_map(|w| &w.pos).filter(|p| p.coin == coin) {
            let (l, s) = r.get_or_insert((0.0, 0.0));
            if p.szi >= 0.0 { *l += p.value } else { *s += p.value }
        }
        r
    }
    pub fn whale_long(&self, coin: &str) -> Option<f64> { self.whale_split(coin).filter(|(l, s)| l + s > 0.0).map(|(l, s)| l / (l + s) * 100.0) }
    pub fn whale_liqs(&self, coin: &str) -> Vec<(f64, f64)> {
        self.whales.iter().flat_map(|w| &w.pos).filter(|p| p.coin == coin && p.liq > 0.0).map(|p| (p.liq, p.value)).collect()
    }
    pub fn estimate(&self, p: &Pair, n: usize, range: f64) -> Vec<c::Bucket> {
        if self.extra.coin != p.name || self.extra.candles.is_empty() { return vec![]; }
        let v: Vec<(f64, f64)> = self.extra.candles.iter().map(|b| (b.close, b.vol)).collect();
        c::liq_estimate(&v, p.oi_usd(), p.mid, &self.whale_liqs(&p.name), n, range)
    }
    pub fn fuel(&self, p: &Pair) -> Option<(f64, f64)> { c::fuel(&self.estimate(p, 60, 0.03), p.mid) }
    pub fn pctl(&self, p: &Pair) -> Option<f64> {
        if self.extra.coin != p.name { return None; }
        c::percentile(&self.extra.funding.iter().map(|f| f.1).collect::<Vec<_>>(), p.ctx.funding)
    }
    /// (what was bought minus sold in 15 min, and the price's change)
    pub fn cvd_window(&self, p: &Pair, now: i64) -> Option<(f64, f64)> {
        if self.cvd.coin != p.name { return None; }
        let o = point_at(self.cvd.hist.iter().map(|h| Dot { t: h.0, mark: 0.0, oi: h.1, vol: 0.0, prem: 0.0 }), 15 * 60_000, now)?;
        let was = point_at(p.hist.iter().copied(), 15 * 60_000, now)?;
        Some((self.cvd.cum - o.oi, pct(p.mid, was.mark)?))
    }
    pub fn cvd_signal(&self, p: &Pair, now: i64) -> Option<i32> {
        self.cvd_window(p, now).map(|(d, x)| c::cvd_signal(d, x, p.ctx.vol * 0.25 / 24.0 * 0.05))
    }
    pub fn score(&self, p: &Pair, now: i64) -> c::Score {
        c::score(&c::Inputs { pctl: self.pctl(p), premium: p.prem_mean(H1, now), whale_long: self.whale_long(&p.name), fuel: self.fuel(p), cvd: self.cvd_signal(p, now) })
    }
    /// The chosen coin's candles with the open interest at their close, the last ones without a hole
    pub fn oi_bars(&self) -> Vec<c::OiBar> {
        let Some(p) = self.pair(&self.extra.coin) else { return vec![] };
        let iv = net::tf_ms(&self.extra.interval);
        let mut at: HashMap<i64, f64> = HashMap::new();
        for d in p.slow.iter().chain(&p.hist) { at.insert(d.t / iv, d.oi); }
        let mut out: Vec<c::OiBar> = vec![];
        let mut next = None;
        for b in self.extra.candles.iter().rev() {
            let i = b.time / iv;
            if next.is_some_and(|n| n != i) { break; }
            let Some(oi) = at.get(&i) else { break };
            out.push(c::OiBar { o: b.open, h: b.high, l: b.low, c: b.close, oi: *oi });
            next = Some(i - 1);
        }
        out.reverse();
        out
    }
}

pub type Shared = Arc<Mutex<Store>>;
fn lock(s: &Shared) -> MutexGuard<'_, Store> { s.lock().unwrap_or_else(|e| e.into_inner()) }

fn cache(name: &str) -> PathBuf {
    let base = std::env::var_os("XDG_CACHE_HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".cache"));
    base.join("hyperv-nativa").join(name)
}
fn write(name: &str, data: &[u8]) {
    let f = cache(name);
    let tmp = f.with_extension("tmp");
    let _ = std::fs::create_dir_all(f.parent().unwrap());
    if let Err(e) = std::fs::File::create(&tmp).and_then(|mut h| h.write_all(data)).and_then(|_| std::fs::rename(&tmp, &f)) {
        eprintln!("hyperv: {}: {e}", f.display());
    }
}
/// The minutes of the coins the server follows: name length, name, count, then t oi mark
fn save_oi(s: &Store) {
    let mut b = b"HVOI1".to_vec();
    for p in s.pairs.iter().filter(|p| p.from != i64::MAX && p.gap.is_none()) {
        b.push(p.name.len() as u8);
        b.extend(p.name.as_bytes());
        b.extend((p.slow.len() as u32).to_le_bytes());
        for d in &p.slow { b.extend(d.t.to_le_bytes()); b.extend(d.oi.to_le_bytes()); b.extend(d.mark.to_le_bytes()); }
    }
    if b.len() > 5 { write("oi.bin", &b); }
}
fn load_oi(s: &mut Store) -> Option<()> {
    let mut b = vec![];
    std::fs::File::open(cache("oi.bin")).ok()?.take(64 << 20).read_to_end(&mut b).ok()?;
    let mut r = b.strip_prefix(b"HVOI1")?;
    fn cut<'a>(r: &mut &'a [u8], n: usize) -> Option<&'a [u8]> { let (a, b) = r.split_at_checked(n)?; *r = b; Some(a) }
    let since = now_ms() - SLOW;
    while !r.is_empty() {
        let n = cut(&mut r, 1)?[0] as usize;
        let name = std::str::from_utf8(cut(&mut r, n)?).ok()?.to_string();
        let count = u32::from_le_bytes(cut(&mut r, 4)?.try_into().ok()?) as usize;
        let v: VecDeque<Dot> = cut(&mut r, count.checked_mul(24)?)?.chunks_exact(24).map(|d| {
            let f = |i: usize| f64::from_le_bytes(d[i..i + 8].try_into().unwrap());
            Dot { t: i64::from_le_bytes(d[..8].try_into().unwrap()), oi: f(8), mark: f(16), vol: f64::NAN, prem: f64::NAN }
        }).filter(|d| d.t > since).collect();
        if let (Some(a), Some(z)) = (v.front(), v.back()) {
            let (a, z) = (a.t, z.t);
            let p = s.pair_mut(&name);
            (p.from, p.gap, p.slow) = (a, Some(z), v);
        }
    }
    Some(())
}

// ── Threads ─────────────────────────────────────────────────────────────

fn bump(qt: &Qt) { let _ = qt.queue(|m| { let r = m.rust().rev; m.set_rev(r.wrapping_add(1)); }); }
const MARKET: [&str; 7] = ["ranking", "map", "liq", "flow", "whales", "wallet", "funds"];
fn needs_whales(v: &str) -> bool { matches!(v, "liq" | "flow" | "whales") }
fn needs_coin(v: &str) -> bool { matches!(v, "liq" | "flow") }

fn ctx_loop(s: Shared, stop: Stop, qt: Qt) {
    while !stop.load(Ordering::Relaxed) {
        let r = net::hl(json!({ "type": "metaAndAssetCtxs" }));
        if stop.load(Ordering::Relaxed) { return; }
        {
            let mut g = lock(&s);
            if let Err(e) = r.and_then(|r| g.take_ctx(&r, now_ms())) { g.error = e; }
        }
        bump(&qt);
        let t = now_ms();
        while !stop.load(Ordering::Relaxed) && now_ms() - t < if MARKET.contains(&lock(&s).view.as_str()) { 5000 } else { 60_000 } {
            std::thread::sleep(Duration::from_millis(200));
        }
    }
}

/// Looks every second whether some coin lacks past data and asks the server for it
fn seed_loop(s: Shared, stop: Stop, qt: Qt) {
    let mut asked: Option<String> = None;
    let mut failed = 0;
    let mut busy = false;                 // more coins to ask for: no wait
    while !stop.load(Ordering::Relaxed) {
        if !std::mem::take(&mut busy) { net::wait(&stop, 1000); }
        let (url, view, ready) = { let g = lock(&s); (g.server.clone(), g.view.clone(), g.at > 0) };
        if url.is_empty() || !ready || !MARKET.contains(&view.as_str()) { continue; }
        if asked.as_ref() != Some(&url) {
            match net::get(&format!("{url}/coins")) {
                Ok(v) => {
                    let set: HashSet<String> = v.as_array().into_iter().flatten().filter_map(|c| c.as_str().map(String::from)).collect();
                    let mut g = lock(&s);
                    g.server_note = format!("{} monedas con historial", set.len());
                    g.served = set;
                    asked = Some(url.clone());
                }
                Err(e) => {
                    { let mut g = lock(&s); g.server_note = "el servidor no responde".into(); g.served.clear(); }
                    eprintln!("hyperv: servidor: {e}");
                    bump(&qt);
                    net::wait(&stop, 30_000);
                    continue;
                }
            }
            bump(&qt);
        }
        let now = now_ms();
        let job = {
            let g = lock(&s);
            let need = |p: &Pair| now - if needs_coin(&view) && p.name == g.sel { 72 * H1 } else if view == "flow" { 25 * H1 } else { FAST };
            // the chosen one first, then the big ones
            let mut v: Vec<&Pair> = g.pairs.iter().filter(|p| g.served.contains(&p.name)).collect();
            v.sort_by(|a, b| (b.name == g.sel).cmp(&(a.name == g.sel)).then(b.oi_usd().total_cmp(&a.oi_usd())));
            v.iter().find_map(|p| {
                let need = need(p);
                if p.from > need + M5 { Some((p.name.clone(), need, true)) } else { p.gap.map(|g| {
                    let short = p.hist.front().is_none_or(|h| h.t > now - FAST + M5);
                    (p.name.clone(), if short { g.min(now - FAST) } else { g }, false)
                }) }
            })
        };
        let Some((coin, since, whole)) = job else { continue };
        match net::get(&format!("{url}/oi?coin={coin}&since_ms={since}")) {
            Ok(v) => {
                let rows: Vec<Dot> = v.as_array().into_iter().flatten().map(|r| Dot { t: r["ts_ms"].as_i64().unwrap_or(0), mark: num(&r["mark_px"]), oi: num(&r["oi"]), vol: f64::NAN, prem: f64::NAN }).filter(|d| d.t > 0 && d.oi.is_finite()).collect();
                let mut g = lock(&s);
                let p = g.pair_mut(&coin);
                if whole { p.from = since; }
                p.gap = None;
                p.seed(&rows, now_ms());
                (failed, busy) = (0, true);
                drop(g);
                bump(&qt);
            }
            Err(e) => {
                eprintln!("hyperv: servidor, {coin}: {e}");
                failed += 1;
                net::wait(&stop, if failed > 2 { 30_000 } else { 2000 });
                continue;
            }
        }
    }
}

/// Addresses of tokens, not of people
pub fn is_system(a: &str) -> bool {
    let h = a.trim_start_matches("0x").to_lowercase();
    h.len() == 40 && (h.bytes().all(|b| b == b'2') || (h.starts_with("20") && h[2..36].bytes().all(|b| b == b'0')))
}
/// The 100 richest of the leaderboard: 40 MB to download, so once a day and kept
fn richest() -> Res<Vec<String>> {
    let f = cache("ballenas.json");
    let age = f.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok());
    let old: Vec<String> = std::fs::read_to_string(&f).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    if !old.is_empty() && age.is_some_and(|a| a < Duration::from_secs(86_400)) { return Ok(old); }
    #[derive(serde::Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Row { eth_address: String, account_value: String }
    #[derive(serde::Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Board { leaderboard_rows: Vec<Row> }
    let r = net::big("https://stats-data.hyperliquid.xyz/Mainnet/leaderboard").and_then(|r| serde_json::from_reader::<_, Board>(std::io::BufReader::new(r)).map_err(|e| e.to_string()));
    let mut v: Vec<(f64, String)> = match r {
        Ok(b) => b.leaderboard_rows.into_iter().filter(|r| !is_system(&r.eth_address)).map(|r| (r.account_value.parse().unwrap_or(0.0), r.eth_address)).collect(),
        Err(_) if !old.is_empty() => return Ok(old),
        Err(e) => return Err(e),
    };
    v.sort_by(|a, b| b.0.total_cmp(&a.0));
    let v: Vec<String> = v.into_iter().take(100).map(|x| x.1).collect();
    write("ballenas.json", json!(v).to_string().as_bytes());
    Ok(v)
}
fn whale_loop(s: Shared, stop: Stop, qt: Qt) {
    let mut addrs: Vec<String> = vec![];
    let off = |s: &Shared| !needs_whales(&lock(s).view);
    while !stop.load(Ordering::Relaxed) {
        if off(&s) { net::wait(&stop, 400); continue; }
        if addrs.is_empty() {
            lock(&s).whale_note = "Buscando las 100 cuentas más grandes (40 MB, una vez al día)…".into();
            bump(&qt);
            match richest() {
                Ok(a) => addrs = a,
                Err(e) => { lock(&s).whale_note = format!("Ballenas: {e}"); bump(&qt); net::wait(&stop, 15_000); continue; }
            }
        }
        let (t, mut out, mut bad) = (now_ms(), vec![], 0);
        for (i, a) in addrs.iter().enumerate() {
            while off(&s) && !stop.load(Ordering::Relaxed) { net::wait(&stop, 400); }
            if stop.load(Ordering::Relaxed) { return; }
            match net::hl(json!({ "type": "clearinghouseState", "user": a })) {
                Ok(st) => { let pos = positions(&st); if !pos.is_empty() { out.push(Whale { addr: a.clone(), value: num(&st["marginSummary"]["accountValue"]), pos }); } }
                Err(_) => bad += 1,
            }
            let last = i + 1 == addrs.len();
            if (i + 1) % 10 == 0 || last {
                let mut g = lock(&s);
                let first = g.whales.len() <= out.len();
                let fails = if bad > 0 { format!(" · {bad} fallaron") } else { String::new() };
                g.whale_note = if last || !first { format!("{} de {} cuentas con posiciones{fails}", if last { out.len() } else { g.whales.len() }, addrs.len()) } else { format!("Leyendo cuentas: {} de {}{fails}", i + 1, addrs.len()) };
                // the first round shows as it comes; later ones, whole
                if last { g.whales = std::mem::take(&mut out); }
                else if first { g.whales = out.iter().map(|w| Whale { addr: w.addr.clone(), value: w.value, pos: w.pos.clone() }).collect(); }
                drop(g);
                bump(&qt);
            }
            net::wait(&stop, 200);
        }
        net::wait(&stop, (60_000 - (now_ms() - t)).max(1000) as u64);
    }
}

fn funding_history(coin: &str) -> Res<Vec<(i64, f64)>> {
    let (mut start, mut out) = (now_ms() - 30 * D1, vec![]);
    for _ in 0..4 {
        let r = net::hl(json!({ "type": "fundingHistory", "coin": coin, "startTime": start }))?;
        let v: Vec<(i64, f64)> = r.as_array().into_iter().flatten().map(|x| (x["time"].as_i64().unwrap_or(0), num(&x["fundingRate"]))).collect();
        let n = v.len();
        start = v.last().map_or(start, |x| x.0 + 1);
        out.extend(v);
        if n < 450 { break; }
    }
    Ok(out)
}
/// Candles (every minute) and funding of the chosen coin
fn coin_loop(s: Shared, stop: Stop, qt: Qt) {
    let mut last = 0;
    while !stop.load(Ordering::Relaxed) {
        net::wait(&stop, 200);
        let (view, sel, iv, same) = { let g = lock(&s); (g.view.clone(), g.sel.clone(), g.interval.clone(), g.extra.coin == g.sel && g.extra.interval == g.interval) };
        if !needs_coin(&view) || sel.is_empty() || (same && now_ms() - last < 60_000) { continue; }
        last = now_ms();
        let old = { let g = lock(&s); (g.extra.coin == sel && now_ms() - g.extra.funding.last().map_or(0, |f| f.0) < H1 + 60_000).then(|| g.extra.funding.clone()) };
        let r = net::bars(&format!("HYPERLIQUID:{sel}"), &iv, None, 180).and_then(|b| Ok((b, match old { Some(f) => f, None => funding_history(&sel)? })));
        let mut g = lock(&s);
        if g.sel != sel || g.interval != iv { last = 0; continue; }
        g.extra = match r {
            Ok((candles, funding)) => Extra { coin: sel, interval: iv, candles, funding, error: String::new() },
            Err(error) => Extra { coin: sel, interval: iv, error, ..Default::default() },
        };
        drop(g);
        bump(&qt);
    }
}
/// Bought minus sold, live (flow view only)
fn cvd_loop(s: Shared, stop: Stop, qt: Qt) {
    while !stop.load(Ordering::Relaxed) {
        net::wait(&stop, 300);
        let (coin, url) = { let g = lock(&s); if g.view != "flow" || g.sel.is_empty() { continue; } (g.sel.clone(), if g.served.contains(&g.sel) { g.server.clone() } else { String::new() }) };
        let mut st = Cvd { coin: coin.clone(), since: now_ms(), ..Default::default() };
        if !url.is_empty() {
            if let Ok(v) = net::get(&format!("{url}/delta?coin={coin}&since_ms={}", now_ms() - 6 * H1)) {
                for r in v.as_array().into_iter().flatten() {
                    let t = r["minute_ms"].as_i64().unwrap_or(0);
                    if !st.server { (st.server, st.since) = (true, t); }
                    st.cum += num(&r["buy_vol"]) - num(&r["sell_vol"]);
                    st.hist.push_back((t + 60_000, st.cum));
                }
            }
        }
        lock(&s).cvd = st;
        bump(&qt);
        // its own stop: another coin or view ends it
        let mine: Stop = Default::default();
        let feed = { let (s, mine, coin) = (s.clone(), mine.clone(), coin.clone()); std::thread::spawn(move || net::hl_subscribe(json!({ "type": "trades", "coin": coin }), &mine, |d| {
            let mut g = lock(&s);
            if g.cvd.coin != coin { return; }
            for t in d.as_array().into_iter().flatten() {
                let n = num(&t["px"]) * num(&t["sz"]);
                if n.is_finite() { g.cvd.cum += if t["side"] == "B" { n } else { -n }; }
            }
            let (t, cum) = (now_ms(), g.cvd.cum);
            match g.cvd.hist.back_mut() { Some(l) if t - l.0 < 2000 => l.1 = cum, _ => g.cvd.hist.push_back((t, cum)) }
            while g.cvd.hist.len() > 3000 { g.cvd.hist.pop_front(); }
        })) };
        while !stop.load(Ordering::Relaxed) && { let g = lock(&s); g.view == "flow" && g.sel == coin } { std::thread::sleep(Duration::from_millis(200)); }
        mine.store(true, Ordering::Relaxed);
        let _ = feed.join();
    }
}
/// The account followed: every 10 s, its fills and transfers every minute
fn wallet_loop(s: Shared, stop: Stop, qt: Qt) {
    let (mut who, mut at, mut fills_at) = (String::new(), 0, 0);
    while !stop.load(Ordering::Relaxed) {
        net::wait(&stop, 200);
        let (view, addr) = { let g = lock(&s); (g.view.clone(), g.wallet.addr.clone()) };
        if view != "wallet" || addr.is_empty() || (addr == who && now_ms() - at < 10_000) { continue; }
        if addr != who { fills_at = 0; }
        (who, at) = (addr.clone(), now_ms());
        let ask = |t: &str| net::hl(json!({ "type": t, "user": addr }));
        let (st, spot) = (ask("clearinghouseState"), ask("spotClearinghouseState").unwrap_or(Value::Null));
        let more = (st.is_ok() && now_ms() - fills_at > 60_000).then(|| {
            fills_at = now_ms();
            let list = |v: Res<Value>| match v { Ok(Value::Array(a)) => a, _ => vec![] };
            (list(net::hl(json!({ "type": "userFills", "user": addr, "aggregateByTime": true }))), list(net::hl(json!({ "type": "userNonFundingLedgerUpdates", "user": addr, "startTime": now_ms() - 365 * D1 }))))
        });
        let mut g = lock(&s);
        if g.wallet.addr != addr { continue; }
        match st { Ok(v) => { (g.wallet.state, g.wallet.spot) = (v, spot); g.wallet.error.clear(); } Err(e) => g.wallet.error = e }
        if let Some((f, m)) = more { (g.wallet.fills, g.wallet.moves) = (f, m); }
        drop(g);
        bump(&qt);
    }
}

// ── The object ──────────────────────────────────────────────────────────

pub struct MarketRust { rev: i32, pub store: Shared, stop: Option<Stop> }
impl Default for MarketRust {
    fn default() -> Self {
        let mut s = Store { interval: "1h".into(), sel: "BTC".into(), ..Default::default() };
        if load_oi(&mut s).is_none() { s = Store { interval: "1h".into(), sel: "BTC".into(), ..Default::default() }; }
        MarketRust { rev: 0, store: Arc::new(Mutex::new(s)), stop: None }
    }
}
impl qobject::Market {
    fn view(&self, name: &QString, args: &QString) -> QString {
        let a: Value = serde_json::from_str(&args.to_string()).unwrap_or(Value::Null);
        QString::from(&views::view(&lock(&self.rust().store), &name.to_string(), &a, now_ms()).to_string())
    }
    fn act(mut self: Pin<&mut Self>, what: &QString, arg: &QString) {
        let arg = arg.to_string();
        let s = self.rust().store.clone();
        match what.to_string().as_str() {
            "start" => {
                if self.rust().stop.is_some() { return; }
                let stop: Stop = Default::default();
                self.as_mut().rust_mut().stop = Some(stop.clone());
                for run in [ctx_loop, seed_loop, whale_loop, coin_loop, cvd_loop, wallet_loop] {
                    let (s, stop, qt) = (s.clone(), stop.clone(), self.qt_thread());
                    std::thread::spawn(move || run(s, stop, qt));
                }
            }
            "pause" => if let Some(p) = self.as_mut().rust_mut().stop.take() {
                p.store(true, Ordering::Relaxed);
                save_oi(&lock(&s));
            },
            "show" => lock(&s).view = arg,
            "select" => lock(&s).sel = arg,
            "interval" => lock(&s).interval = arg,
            "server" => { crate::net::set_server(&arg); let mut g = lock(&s); if g.server != arg { g.server = arg; g.served.clear(); g.server_note = "conectando…".into(); } }
            "follow" => { let mut g = lock(&s); if g.wallet.addr != arg { g.wallet = Followed { addr: arg, ..Default::default() }; } }
            _ => {}
        }
        let r = self.rust().rev;
        self.set_rev(r.wrapping_add(1));
    }
}

/// Real data and what comes out of it, to compare with hyperV's own code (tests/compare-hl.mjs)
pub fn dump(server: &str, coin: &str) -> Res<Value> {
    let (snap, mut s) = (net::hl(json!({ "type": "metaAndAssetCtxs" }))?, Store { sel: coin.into(), interval: "1h".into(), ..Default::default() });
    let now = now_ms();
    s.take_ctx(&snap, now)?;
    let mut seeds = json!({});
    for c in [coin, "ETH", "HYPE", "DOGE"] {
        let v = net::get(&format!("{server}/oi?coin={c}&since_ms={}", now - 72 * H1))?;
        let rows: Vec<Dot> = v.as_array().into_iter().flatten().map(|r| Dot { t: r["ts_ms"].as_i64().unwrap_or(0), mark: num(&r["mark_px"]), oi: num(&r["oi"]), vol: f64::NAN, prem: f64::NAN }).collect();
        s.pair_mut(c).from = now - 72 * H1;
        s.pair_mut(c).seed(&rows, now);
        seeds[c] = v;
    }
    let mut states = vec![];
    for a in richest()?.iter().take(12) {
        let st = net::hl(json!({ "type": "clearinghouseState", "user": a }))?;
        s.whales.push(Whale { addr: a.clone(), value: num(&st["marginSummary"]["accountValue"]), pos: positions(&st) });
        states.push(st);
    }
    let candles = net::bars(&format!("HYPERLIQUID:{coin}"), "1h", None, 180)?;
    let funding = funding_history(coin)?;
    s.extra = Extra { coin: coin.into(), interval: "1h".into(), candles, funding, error: String::new() };
    let p = s.pair(coin).unwrap();
    let bars = s.oi_bars();
    let d = c::density(&bars);
    let sc = s.score(p, now);
    let f = |v: Option<f64>| v.map_or(Value::Null, |v| json!(v));
    Ok(json!({
        "now": now, "coin": coin, "snap": snap, "seeds": seeds, "states": states, "funding": s.extra.funding,
        "candles": s.extra.candles.iter().map(|b| json!({ "o": b.open, "h": b.high, "l": b.low, "c": b.close, "v": b.vol })).collect::<Vec<_>>(),
        "bars": bars.iter().map(|b| json!({ "o": b.o, "h": b.h, "l": b.l, "c": b.c, "oi": b.oi })).collect::<Vec<_>>(),
        "out": {
            "pairs": s.pairs.iter().map(|p| json!({ "n": p.name, "chg": f(p.chg()), "apr": p.apr(), "prem": f(p.prem()), "oi": p.oi_usd(),
                "d5": f(p.oi_pct(M5, now)), "d1": f(p.oi_pct(H1, now)), "x1": f(p.px_pct(H1, now)), "u1": f(p.oi_flow(H1, now)), "u4": f(p.oi_flow(H4, now)), "u24": f(p.oi_flow(D1, now)),
                "p24": f(p.oi_pct_slow(D1, now)), "wl": f(s.whale_long(&p.name)) })).collect::<Vec<_>>(),
            "est": s.estimate(p, 40, 0.15).iter().map(|b| json!([b.px, b.long, b.short, b.whale])).collect::<Vec<_>>(),
            "fuel": s.fuel(p).map(|f| json!([f.0, f.1])), "pctl": f(s.pctl(p)), "score": [sc.bear, sc.bull, sc.avail],
            "dens": d.map(|d| json!({ "alive": d.alive, "odd": d.odd, "top": c::top_bins(&d, p.mid, 12) })),
            "liq": [c::liq_price(100.0, 10.0, 40.0, true), c::liq_price(100.0, 10.0, 40.0, false)],
        } }))
}
