//! On-chain figures of Bitcoin, from Bitview (bitview.space: free, without a
//! key, data under CC BY 4.0). CVDD (Cumulative Value-Days Destroyed, Willy
//! Woo): every coin day destroyed at the price of then, over 6 million times
//! the age of Bitcoin in days. The price has touched it at the bottoms.
//! With it, the price before the exchanges here had one (2010 to 2017).
//! One value a day: kept on disk, asked for when a day is missing.

use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;

use serde_json::{json, Value};

use crate::calc::Bar;
use crate::net;

const URL: &str = "https://bitview.space/api/series";
const DAY: i64 = 86_400_000;
/// Bitview's day 0, 2009-01-01
const DAY0: i64 = 14_245 * DAY;
/// How many days of old prices: up to January 2024, later than the first bar of any market here
const OLD_DAYS: i64 = 5_500;
const EVERY: i64 = 3 * 3_600_000;

#[derive(Clone, Default, Debug, PartialEq)]
pub struct Data {
    /// day (ms, 00:00 UTC) and dollars, in time order
    pub cvdd: Vec<(i64, f64)>,
    /// day, open, high, low, close
    pub old: Vec<(i64, [f64; 4])>,
}

fn file() -> PathBuf {
    std::env::var_os("XDG_CACHE_HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".cache")).join("hyperv-nativa/bitview.json")
}

/// The days of an answer: {start, data}
fn days(v: &Value) -> impl Iterator<Item = (i64, &Value)> {
    let start = v["start"].as_i64().unwrap_or(0);
    v["data"].as_array().into_iter().flatten().enumerate().map(move |(i, x)| (DAY0 + (start + i as i64) * DAY, x))
}
fn values(v: &Value) -> Vec<(i64, f64)> {
    days(v).filter_map(|(t, x)| Some((t, x.as_f64()?))).filter(|r| r.1 > 0.0).collect()
}
fn prices(v: &Value) -> Vec<(i64, [f64; 4])> {
    days(v).filter_map(|(t, x)| {
        let p = [x[0].as_f64()?, x[1].as_f64()?, x[2].as_f64()?, x[3].as_f64()?];
        p.iter().all(|p| *p > 0.0).then_some((t, p))
    }).collect()
}

/// What is on disk, and when it was asked for (0: never)
pub fn kept() -> (Data, i64) {
    let v: Value = std::fs::read(file()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    (Data { cvdd: values(&v["cvdd"]), old: prices(&v["old"]) }, v["asked"].as_i64().unwrap_or(0))
}

/// Is a finished day missing, and was it long ago that it was asked for?
fn due(d: &Data, asked: i64, now: i64) -> bool {
    let yesterday = (now.div_euclid(DAY) - 1) * DAY;
    d.cvdd.last().is_none_or(|r| r.0 < yesterday) && !(0..EVERY).contains(&(now - asked))
}

fn fetch() -> net::Res<Data> {
    let cvdd = net::get(&format!("{URL}/cvdd/day1"))?;
    // the old prices do not change
    let kept: Value = std::fs::read(file()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    let old = if prices(&kept["old"]).is_empty() { net::get(&format!("{URL}/price_ohlc/day1?start=0&end={OLD_DAYS}"))? } else { kept["old"].clone() };
    let d = Data { cvdd: values(&cvdd), old: prices(&old) };
    if d.cvdd.is_empty() { return Err("respuesta sin datos".into()); }
    let slim = |v: &Value| json!({ "start": v["start"], "data": v["data"] });
    let text = json!({ "asked": net::now_ms(), "cvdd": slim(&cvdd), "old": slim(&old) }).to_string();
    let (f, tmp) = (file(), file().with_extension("tmp"));
    let _ = std::fs::create_dir_all(f.parent().unwrap_or(&f));
    if let Err(e) = std::fs::write(&tmp, text).and_then(|_| std::fs::rename(&tmp, &f)) { eprintln!("hyperv: {}: {e}", f.display()); }
    Ok(d)
}

/// How long until the next try after a failure
pub const RETRY: Duration = Duration::from_secs(5 * 60);
/// When the last request failed (ms). Held while asking, so two threads (a quick
/// change of bar size) never ask for the same.
static FAILED: Mutex<i64> = Mutex::new(0);

/// All of it, with the days that were missing
pub fn news() -> net::Res<Data> {
    let mut failed = FAILED.lock().unwrap_or_else(|e| e.into_inner());
    let (d, asked) = kept();
    let now = net::now_ms();
    if !due(&d, asked, now) { return Ok(d); }
    if (0..RETRY.as_millis() as i64).contains(&(now - *failed)) { return Err("hace poco que ha fallado".into()); }
    let r = fetch();
    *failed = if r.is_err() { now } else { 0 };
    r
}

/// The old prices as bars of `iv` (a day or more) that end where `first` begins
pub fn before(old: &[(i64, [f64; 4])], first: i64, iv: i64) -> Vec<Bar> {
    let mut out: Vec<Bar> = vec![];
    if iv < DAY { return out; }
    for (t, [open, high, low, close]) in old.iter().filter(|d| d.0 < first) {
        let time = first + (t - first).div_euclid(iv) * iv;
        match out.last_mut().filter(|b| b.time == time) {
            Some(b) => { b.high = b.high.max(*high); b.low = b.low.min(*low); b.close = *close; }
            None => out.push(Bar { time, open: *open, high: *high, low: *low, close: *close, vol: 0.0 }),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_the_answer() {
        // 2026-12-22 is its day 6564
        let v = json!({ "start": 6564, "data": [51439.7, null, 51517.19] });
        assert_eq!(values(&v), vec![(1797897600000, 51439.7), (1798070400000, 51517.19)]);
        assert_eq!(prices(&json!({ "start": 0, "data": [[0.0, 0.0, 0.0, 0.0], [1.0, 4.0, 0.5, 2.0]] })), vec![(DAY0 + DAY, [1.0, 4.0, 0.5, 2.0])]);
        assert!(values(&json!({ "error": "x" })).is_empty());
    }
    #[test]
    fn asks_seldom() {
        let now = 1000 * DAY + 5 * 3_600_000;
        let d = |t: i64| Data { cvdd: vec![(t * DAY, 1.0)], old: vec![] };
        assert!(due(&Data::default(), 0, now));
        assert!(!due(&d(999), 0, now)); // yesterday is there
        assert!(due(&d(998), now - EVERY, now));
        assert!(!due(&d(998), now - EVERY + 1, now));
    }
    #[test]
    fn old_prices_as_bars() {
        let old: Vec<_> = (0..20).map(|i| (i * DAY, [1.0, 2.0 + i as f64, 0.5, 1.5])).collect();
        let d = before(&old, 18 * DAY, DAY);
        assert_eq!((d.len(), d[17].time), (18, 17 * DAY));
        // weeks counted back from the first bar; the oldest one is not whole
        let w = before(&old, 18 * DAY, 7 * DAY);
        assert_eq!(w.iter().map(|b| b.time / DAY).collect::<Vec<_>>(), [-3, 4, 11]);
        assert_eq!((w[2].high, w[2].low), (19.0, 0.5));
        assert!(before(&old, 18 * DAY, 3_600_000).is_empty());
    }
}
