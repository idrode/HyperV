//! Binance (spot and USDT perpetuals) and Hyperliquid: history over HTTP,
//! live over WebSocket. Blocking code: each use has its own thread.

use std::net::{TcpStream, ToSocketAddrs};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::{json, Value};
use tungstenite::Message;

use crate::calc::Bar;

pub type Res<T> = Result<T, String>;
pub type Stop = Arc<AtomicBool>;

pub const FAPI: &str = "https://fapi.binance.com";
const SPOT: &str = "https://data-api.binance.vision/api/v3";
const HL: &str = "https://api.hyperliquid.xyz/info";
const SPOT_WS: &str = "wss://data-stream.binance.vision/stream?streams=";
// the old fstream.binance.com/stream connects but sends nothing any more
const PERP_WS: &str = "wss://fstream.binance.com/market/stream?streams=";
const HL_WS: &str = "wss://api.hyperliquid.xyz/ws";

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Venue {
    Spot,
    Perp,
    Hl,
}

/// "BINANCE:BTCUSDT", "BINANCE:BTCUSDT.P" or "HYPERLIQUID:BTC" -> where, and its name there
pub fn parse(sym: &str) -> (Venue, String) {
    let (v, t) = sym.split_once(':').unwrap_or(("BINANCE", sym));
    if v == "HYPERLIQUID" {
        (Venue::Hl, t.to_string())
    } else if let Some(p) = t.strip_suffix(".P") {
        (Venue::Perp, p.to_string())
    } else {
        (Venue::Spot, t.to_string())
    }
}

pub fn split_pair(sym: &str) -> (String, String) {
    let (v, t) = parse(sym);
    if v == Venue::Hl {
        return (t, "USD".into());
    }
    for q in ["USDT", "FDUSD", "USDC", "TUSD", "USD1", "BTC", "ETH", "BNB", "EUR", "TRY", "BRL", "JPY"] {
        if let Some(b) = t.strip_suffix(q).filter(|b| !b.is_empty()) {
            return (b.into(), q.into());
        }
    }
    (t, String::new())
}

pub fn kind(sym: &str) -> &'static str {
    match parse(sym).0 { Venue::Spot => "Binance · Spot", Venue::Perp => "Binance · Perpetuo", Venue::Hl => "Hyperliquid · Perpetuo" }
}

pub fn tf_ms(tf: &str) -> i64 {
    let (n, u) = tf.split_at(tf.len().saturating_sub(1));
    n.parse::<i64>().unwrap_or(1) * match u { "m" => 60_000, "h" => 3_600_000, "d" => 86_400_000, "w" => 604_800_000, _ => 60_000 }
}

pub fn now_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}

/// A number, sent as a number or as text
pub fn num(v: &Value) -> f64 {
    v.as_f64().or_else(|| v.as_str().and_then(|s| s.parse().ok())).unwrap_or(f64::NAN)
}

static AGENT: Mutex<Option<ureq::Agent>> = Mutex::new(None);
fn agent() -> ureq::Agent {
    AGENT.lock().unwrap().get_or_insert_with(|| ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(12))).build().into()).clone()
}
/// Closes the idle connections: on the phone any packet that arrives wakes it from sleep
pub fn hang_up() {
    *AGENT.lock().unwrap() = None;
}
/// Is a built-in panel lit? (yes if there is none to ask)
pub fn screen_on() -> bool {
    let mut any = false;
    for d in std::fs::read_dir("/sys/class/drm").into_iter().flatten().flatten() {
        let n = d.file_name();
        let n = n.to_string_lossy();
        if n.contains("-DSI-") || n.contains("-eDP-") {
            if let Ok(v) = std::fs::read_to_string(d.path().join("dpms")) {
                if v.trim() == "On" {
                    return true;
                }
                any = true;
            }
        }
    }
    !any
}
pub fn get(url: &str) -> Res<Value> {
    agent().get(url).call().map_err(|e| e.to_string())?.body_mut().with_config().limit(40 << 20).read_json().map_err(|e| e.to_string())
}
/// A picture; None if there is none at that address
pub fn picture(url: &str) -> Res<Option<Vec<u8>>> {
    match agent().get(url).call() {
        Ok(mut r) => crate::icons::read(r.body_mut().with_config().limit(4 << 20).reader()),
        Err(ureq::Error::StatusCode(400..=499)) => Ok(None),
        Err(e) => Err(e.to_string()),
    }
}
/// Something big, read as it comes
pub fn big(url: &str) -> Res<impl std::io::Read> {
    let a: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(180))).build().into();
    Ok(a.get(url).call().map_err(|e| e.to_string())?.into_body().into_with_config().limit(200 << 20).reader())
}
pub fn hl(body: Value) -> Res<Value> {
    agent().post(HL).send_json(body).map_err(|e| e.to_string())?.body_mut().with_config().limit(40 << 20).read_json().map_err(|e| e.to_string())
}

/// The last `limit` bars, or those before `end`
pub fn bars(sym: &str, tf: &str, end: Option<i64>, limit: i64) -> Res<Vec<Bar>> {
    let (v, t) = parse(sym);
    let mut out: Vec<Bar> = if v == Venue::Hl {
        let end = end.unwrap_or_else(now_ms);
        let r = hl(json!({ "type": "candleSnapshot", "req": { "coin": t, "interval": tf, "startTime": end - limit * tf_ms(tf), "endTime": end } }))?;
        r.as_array().ok_or("respuesta rara")?.iter().map(hl_bar).collect()
    } else {
        let base = if v == Venue::Perp { format!("{FAPI}/fapi/v1") } else { SPOT.into() };
        let end = end.map(|e| format!("&endTime={e}")).unwrap_or_default();
        let r = get(&format!("{base}/klines?symbol={t}&interval={tf}&limit={limit}{end}"))?;
        r.as_array().ok_or("respuesta rara")?.iter()
            .map(|k| Bar { time: k[0].as_i64().unwrap_or(0), open: num(&k[1]), high: num(&k[2]), low: num(&k[3]), close: num(&k[4]), vol: num(&k[5]) })
            .collect()
    };
    out.retain(|b| b.time > 0 && b.close.is_finite());
    out.sort_by_key(|b| b.time);
    out.dedup_by_key(|b| b.time);
    Ok(out)
}
fn hl_bar(k: &Value) -> Bar {
    Bar { time: k["t"].as_i64().unwrap_or(0), open: num(&k["o"]), high: num(&k["h"]), low: num(&k["l"]), close: num(&k["c"]), vol: num(&k["v"]) }
}

/// Live bars until `stop`. `fresh` runs at each (re)connection, to fill the gap.
pub fn live_bars(sym: &str, tf: &str, stop: &Stop, fresh: impl FnMut(), mut on: impl FnMut(Bar)) {
    let (v, t) = parse(sym);
    let s = t.to_lowercase();
    match v {
        Venue::Hl => socket(HL_WS, Some(json!({ "method": "subscribe", "subscription": { "type": "candle", "coin": t, "interval": tf } })), stop, fresh, |m| {
            if m["channel"] == "candle" {
                on(hl_bar(&m["data"]));
            }
        }),
        _ => socket(&format!("{}{s}@kline_{tf}", if v == Venue::Perp { PERP_WS } else { SPOT_WS }), None, stop, fresh, |m| {
            let k = &m["data"]["k"];
            if k.is_object() {
                on(hl_bar(k)); // same letters
            }
        }),
    }
}

/// Live 24 h figures of Binance pairs: (pair, last, open, high, low, volume in quote)
pub fn live_tickers(perp: bool, pairs: &[String], stop: &Stop, mut on: impl FnMut(&str, [f64; 5])) {
    let streams: Vec<String> = pairs.iter().map(|p| format!("{}@miniTicker", p.to_lowercase())).collect();
    socket(&format!("{}{}", if perp { PERP_WS } else { SPOT_WS }, streams.join("/")), None, stop, || {}, |m| {
        let d = &m["data"];
        if let Some(s) = d["s"].as_str() {
            on(s, [num(&d["c"]), num(&d["o"]), num(&d["h"]), num(&d["l"]), num(&d["q"])]);
        }
    });
}

/// One of Hyperliquid's live channels, until `stop`
pub fn hl_subscribe(sub: Value, stop: &Stop, mut on: impl FnMut(&Value)) {
    let kind = sub["type"].clone();
    socket(HL_WS, Some(json!({ "method": "subscribe", "subscription": sub })), stop, || {}, |m| if m["channel"] == kind { on(&m["data"]) });
}

static SERVER: Mutex<String> = Mutex::new(String::new());
pub fn set_server(u: &str) { *SERVER.lock().unwrap() = u.into(); }
/// From the user's own server
pub fn served(path: &str) -> Res<Value> {
    let u = SERVER.lock().unwrap().clone();
    if u.is_empty() { return Err("sin servidor".into()); }
    get(&format!("{u}{path}"))
}

/// Every trade, until `stop`; `fresh` at each (re)connection
pub fn live_trades(sym: &str, stop: &Stop, fresh: impl FnMut(), mut on: impl FnMut(Vec<crate::foot::Trade>)) {
    let (v, t) = parse(sym);
    if v == Venue::Hl {
        return socket(HL_WS, Some(json!({ "method": "subscribe", "subscription": { "type": "trades", "coin": t } })), stop, fresh, |m| if m["channel"] == "trades" {
            on(m["data"].as_array().into_iter().flatten().map(|t| (t["time"].as_i64().unwrap_or(0), num(&t["px"]), num(&t["sz"]), t["side"] == "B", t["tid"].as_i64().unwrap_or(0))).collect())
        });
    }
    socket(&format!("{}{}@aggTrade", if v == Venue::Perp { PERP_WS } else { SPOT_WS }, t.to_lowercase()), None, stop, fresh, |m| if m["data"]["a"].is_i64() { on(vec![agg(&m["data"])]) });
}
fn agg(a: &Value) -> crate::foot::Trade { (a["T"].as_i64().unwrap_or(0), num(&a["p"]), num(&a["q"]), a["m"] != true, a["a"].as_i64().unwrap_or(0)) }
/// 1000 trades of a Binance pair, oldest first: the last ones, or those before that id
pub fn trades(sym: &str, before: Option<i64>) -> Res<Vec<crate::foot::Trade>> {
    let (v, t) = parse(sym);
    let base = if v == Venue::Perp { format!("{FAPI}/fapi/v1") } else { SPOT.into() };
    let from = before.map(|b| format!("&fromId={}", (b - 1000).max(0))).unwrap_or_default();
    Ok(get(&format!("{base}/aggTrades?symbol={t}&limit=1000{from}"))?.as_array().ok_or("respuesta rara")?.iter().map(agg).collect())
}

pub fn wait(stop: &Stop, ms: u64) {
    let mut left = ms;
    while left > 0 && !stop.load(Ordering::Relaxed) {
        let s = left.min(200);
        std::thread::sleep(Duration::from_millis(s));
        left -= s;
    }
}

fn socket(url: &str, hello: Option<Value>, stop: &Stop, mut fresh: impl FnMut(), mut on: impl FnMut(&Value)) {
    let mut tries = 0u32;
    while !stop.load(Ordering::Relaxed) {
        fresh();
        if let Err(e) = session(url, &hello, stop, &mut on, &mut tries) {
            eprintln!("hyperv: {}: {e}", url.split('?').next().unwrap_or(url));
        }
        wait(stop, (1000u64 << tries.min(5)).min(30_000));
        tries += 1;
    }
}

fn session(url: &str, hello: &Option<Value>, stop: &Stop, on: &mut impl FnMut(&Value), tries: &mut u32) -> Res<()> {
    let s = |e: &dyn std::fmt::Display| e.to_string();
    let host = url.trim_start_matches("wss://").split('/').next().unwrap_or("");
    // the first address that answers (IPv6 may be there and not work)
    let tcp = (host, 443).to_socket_addrs().map_err(|e| s(&e))?
        .find_map(|a| TcpStream::connect_timeout(&a, Duration::from_secs(5)).ok())
        .ok_or("no se pudo conectar")?;
    tcp.set_read_timeout(Some(Duration::from_secs(10))).map_err(|e| s(&e))?;
    tcp.set_write_timeout(Some(Duration::from_secs(10))).map_err(|e| s(&e))?;
    let ctl = tcp.try_clone().map_err(|e| s(&e))?;
    let (mut ws, _) = tungstenite::client_tls(url, tcp).map_err(|e| s(&e))?;
    ctl.set_read_timeout(Some(Duration::from_millis(500))).map_err(|e| s(&e))?;
    if let Some(h) = hello {
        ws.send(Message::text(h.to_string())).map_err(|e| s(&e))?;
    }
    // wall clock on purpose: after the phone sleeps, the old connection is given up at once
    let (mut heard, mut pinged) = (now_ms(), now_ms());
    while !stop.load(Ordering::Relaxed) {
        match ws.read() {
            Ok(m) => {
                heard = now_ms();
                if let Message::Text(t) = &m {
                    if let Ok(v) = serde_json::from_str::<Value>(t.as_str()) {
                        *tries = 0;
                        on(&v);
                    }
                }
            }
            Err(tungstenite::Error::Io(e)) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => {}
            Err(e) => return Err(s(&e)),
        }
        let t = now_ms();
        if t - heard > 45_000 {
            return Err("sin datos: conecto otra vez".into());
        }
        if t - pinged > 15_000 {
            pinged = t;
            let p = if hello.is_some() { Message::text(r#"{"method":"ping"}"#) } else { Message::Ping(Vec::new().into()) };
            ws.send(p).map_err(|e| s(&e))?;
        }
    }
    let _ = ws.close(None);
    Ok(())
}

// ── Open interest (Binance's USDT perpetual of the same coin) ───────────

pub fn oi_period(iv: i64) -> Option<&'static str> {
    Some(match iv { 300_000 => "5m", 900_000 => "15m", 1_800_000 => "30m", 3_600_000 => "1h", 14_400_000 => "4h", _ => return None })
}
pub fn oi_pair(sym: &str, period: &str) -> Res<Option<String>> {
    let mut base = split_pair(sym).0;
    // kPEPE on Hyperliquid = 1000PEPE on Binance
    if base.starts_with('k') && base[1..].starts_with(|c: char| c.is_ascii_uppercase()) {
        base = format!("1000{}", &base[1..]);
    }
    for pair in [format!("{base}USDT"), format!("1000{base}USDT")] {
        match oi_page(&pair, period, None) {
            Ok(r) if !r.is_empty() => return Ok(Some(pair)),
            Ok(_) => {}
            Err(e) if e.contains("400") || e.contains("404") => {}
            Err(e) => return Err(e),
        }
    }
    Ok(None)
}
/// (bar close time, open interest), oldest first
pub fn oi_page(pair: &str, period: &str, end: Option<i64>) -> Res<Vec<(i64, f64)>> {
    let end = end.map(|e| format!("&endTime={e}")).unwrap_or_default();
    let r = get(&format!("{FAPI}/futures/data/openInterestHist?symbol={pair}&period={period}&limit=500{end}"))?;
    Ok(r.as_array().map(|a| a.iter().map(|r| (r["timestamp"].as_i64().unwrap_or(0), num(&r["sumOpenInterest"]))).collect()).unwrap_or_default())
}
/// Right now, given as the close of the bar in course
pub fn oi_now(pair: &str, iv: i64) -> Res<(i64, f64)> {
    let r = get(&format!("{FAPI}/fapi/v1/openInterest?symbol={pair}"))?;
    Ok(((r["time"].as_i64().unwrap_or(0) / iv + 1) * iv, num(&r["openInterest"])))
}
/// All of it back to `from`, in pages; `on` gets each one
pub fn oi_history(pair: &str, period: &str, from: i64, stop: &Stop, mut on: impl FnMut(Vec<(i64, f64)>)) -> Res<()> {
    let mut end = None;
    while !stop.load(Ordering::Relaxed) {
        let p = oi_page(pair, period, end)?;
        let Some(first) = p.first().map(|r| r.0) else { break };
        let older = end.is_none_or(|e| first < e);
        on(p);
        if !older || first <= from {
            break;
        }
        end = Some(first - 1);
    }
    Ok(())
}

// ── The list ────────────────────────────────────────────────────────────

/// last, open 24 h, high, low, volume in quote
pub fn ticker24(sym: &str) -> Res<[f64; 5]> {
    let (v, t) = parse(sym);
    let base = if v == Venue::Perp { format!("{FAPI}/fapi/v1") } else { SPOT.into() };
    let r = get(&format!("{base}/ticker/24hr?symbol={t}"))?;
    Ok([num(&r["lastPrice"]), num(&r["openPrice"]), num(&r["highPrice"]), num(&r["lowPrice"]), num(&r["quoteVolume"])])
}
/// Every Hyperliquid perpetual: name and figures (no high / low there)
pub fn hl_all() -> Res<Vec<(String, [f64; 5])>> {
    let r = hl(json!({ "type": "metaAndAssetCtxs" }))?;
    let names = r[0]["universe"].as_array().ok_or("respuesta rara")?;
    let ctx = r[1].as_array().ok_or("respuesta rara")?;
    Ok(names.iter().zip(ctx).filter(|(n, _)| n["isDelisted"] != true)
        .map(|(n, c)| (n["name"].as_str().unwrap_or("").to_string(), [num(&c["markPx"]), num(&c["prevDayPx"]), f64::NAN, f64::NAN, num(&c["dayNtlVlm"])]))
        .collect())
}
/// Every symbol there is, in the app's spelling
pub fn all_symbols() -> Vec<String> {
    let names = |url: String, suffix: &'static str| {
        std::thread::spawn(move || -> Vec<String> {
            get(&url).ok().and_then(|r| r.as_array().map(|a| a.iter().filter_map(|t| t["symbol"].as_str()).filter(|s| !s.contains('_')).map(|s| format!("BINANCE:{s}{suffix}")).collect())).unwrap_or_default()
        })
    };
    let (a, b) = (names(format!("{SPOT}/ticker/price"), ""), names(format!("{FAPI}/fapi/v1/ticker/price"), ".P"));
    let mut out: Vec<String> = hl_all().unwrap_or_default().into_iter().map(|(n, _)| format!("HYPERLIQUID:{n}")).collect();
    out.extend(b.join().unwrap_or_default());
    out.extend(a.join().unwrap_or_default());
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn names() {
        assert_eq!(parse("BINANCE:BTCUSDT.P"), (Venue::Perp, "BTCUSDT".into()));
        assert_eq!(parse("HYPERLIQUID:kPEPE"), (Venue::Hl, "kPEPE".into()));
        assert_eq!(split_pair("BINANCE:ETHBTC"), ("ETH".into(), "BTC".into()));
        assert_eq!((tf_ms("15m"), tf_ms("4h"), tf_ms("1w")), (900_000, 14_400_000, 604_800_000));
    }
}
