//! Footprint: what was bought and sold at each price of each bar, as in
//! hyperV's footprint.js. Binance: the last trades by pages and then live;
//! Hyperliquid: the user's server and then live.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::{Arc, Mutex};

use serde_json::Value;

use crate::calc::Bar;
use crate::{fmt, net};

pub const MULTS: [i64; 7] = [1, 2, 5, 10, 20, 50, 100];
const MAX_IV: i64 = 86_400_000;
/// time, price, amount, was the buyer the aggressor, id
pub type Trade = (i64, f64, f64, bool, i64);

#[derive(Default, Clone)]
pub struct Rec {
    /// price step -> sold, bought
    pub lv: HashMap<i64, [f64; 2]>,
    pub v: f64,
    pub d: f64,
}
#[derive(Default)]
pub struct Foot {
    pub recs: HashMap<i64, Rec>,
    pub base: f64,
    pub target: f64,
    pub iv: i64,
    pub info: String,
    since: Option<i64>,
    /// without trades: from, to (None: still)
    gaps: Vec<(i64, Option<i64>)>,
    srv_partial: HashSet<i64>,
    first_live: Option<i64>,
    back_max: i64,
    last: i64,
}
pub type Shared = Arc<Mutex<Foot>>;

fn step(x: f64) -> f64 {
    let p = 10f64.powf(x.log10().floor());
    let f = x / p;
    (if f < 1.5 { 1.0 } else if f < 3.0 { 2.0 } else if f < 7.0 { 5.0 } else { 10.0 }) * p
}

impl Foot {
    pub fn new(bars: &[Bar], iv: i64) -> Foot {
        let mut r: Vec<f64> = bars[bars.len().saturating_sub(200)..].iter().map(|b| b.high - b.low).filter(|x| *x > 0.0).collect();
        r.sort_by(f64::total_cmp);
        let med = r.get(r.len() / 2).copied().unwrap_or(bars.last().map_or(1.0, |b| b.close) * 0.001);
        Foot { target: med / 12.0, base: step(med / 60.0), iv, back_max: -1, ..Default::default() }
    }
    pub fn add(&mut self, t: &Trade) {
        let bt = t.0.div_euclid(self.iv) * self.iv;
        let r = self.recs.entry(bt).or_default();
        r.lv.entry((t.1 / self.base + 1e-7).floor() as i64).or_default()[t.3 as usize] += t.2;
        r.v += t.2;
        r.d += if t.3 { t.2 } else { -t.2 };
        self.last = self.last.max(t.0);
    }
    pub fn mult(&self) -> i64 {
        MULTS.into_iter().find(|m| self.base * *m as f64 >= self.target * 0.7).unwrap_or(100)
    }
    pub fn partial(&self, t: i64) -> bool {
        let end = t + self.iv;
        self.since.is_some_and(|s| t < s)
            || self.gaps.iter().any(|(a, b)| t < b.unwrap_or(i64::MAX) && end > *a)
            || (self.srv_partial.contains(&t) && self.gaps.first().is_none_or(|g| end <= g.0))
    }
}

pub struct Level { pub k: i64, pub s: f64, pub b: f64 }
pub struct View {
    /// from above to below
    pub levels: Vec<Level>,
    pub max: f64,
    pub max_vol: f64,
    pub max_d: f64,
    pub poc: i64,
    pub vah: i64,
    pub val: i64,
    /// levels where one side is `ratio` times the other's diagonal one
    pub buy: Vec<i64>,
    pub sell: Vec<i64>,
}
pub fn view(r: &Rec, mult: i64, va: f64, ratio: f64) -> Option<View> {
    let mut m: BTreeMap<i64, [f64; 2]> = BTreeMap::new();
    for (k, v) in &r.lv {
        let e = m.entry(k.div_euclid(mult)).or_default();
        e[0] += v[0];
        e[1] += v[1];
    }
    let (lo, hi) = (*m.keys().next()?, *m.keys().next_back()?);
    let (mut max, mut max_vol, mut max_d, mut tot, mut poc) = (0f64, 0f64, 0f64, 0.0, hi);
    for (k, [s, b]) in m.iter().rev() {
        if s + b > max_vol { poc = *k; }
        max = max.max(*s).max(*b);
        max_vol = max_vol.max(s + b);
        max_d = max_d.max((b - s).abs());
        tot += s + b;
    }
    // value area: from the POC, the neighbour with more volume until `va` of it all
    let vol = |k: i64| m.get(&k).map_or(0.0, |v| v[0] + v[1]);
    let (mut vah, mut val, mut acc) = (poc, poc, vol(poc));
    while acc < tot * va && (vah < hi || val > lo) {
        let up = if vah < hi { vol(vah + 1) } else { -1.0 };
        let dn = if val > lo { vol(val - 1) } else { -1.0 };
        if up >= dn { vah += 1; acc += up } else { val -= 1; acc += dn }
    }
    let (mut buy, mut sell) = (vec![], vec![]);
    for (k, [s, b]) in &m {
        if m.get(&(k - 1)).is_some_and(|x| *b > 0.0 && *b >= ratio * x[0].max(1e-12)) { buy.push(*k); }
        if m.get(&(k + 1)).is_some_and(|x| *s > 0.0 && *s >= ratio * x[1].max(1e-12)) { sell.push(*k); }
    }
    Some(View { levels: m.iter().rev().map(|(k, v)| Level { k: *k, s: v[0], b: v[1] }).collect(), max, max_vol, max_d, poc, vah, val, buy, sell })
}
/// Runs of `n` or more in a row: from, to
pub fn stacks(ks: &[i64], n: usize) -> Vec<(i64, i64)> {
    let (mut out, mut i) = (vec![], 0);
    while i < ks.len() {
        let mut j = i;
        while j + 1 < ks.len() && ks[j + 1] == ks[j] + 1 { j += 1; }
        if j - i + 1 >= n { out.push((ks[i], ks[j])); }
        i = j + 1;
    }
    out
}
/// Short, for a cell
pub fn cell(v: f64) -> String {
    let s = match v {
        v if v == 0.0 => "0".into(),
        v if v >= 1e6 => format!("{:.1}M", v / 1e6),
        v if v >= 1e4 => format!("{:.0}K", v / 1e3),
        v if v >= 1e3 => format!("{:.1}K", v / 1e3),
        v if v >= 100.0 => format!("{v:.0}"),
        v if v >= 10.0 => format!("{v:.1}"),
        v if v >= 1.0 => format!("{v:.2}"),
        v => format!("{v:.3}").trim_start_matches('0').to_string(),
    };
    s.replace('.', ",")
}

/// Bars of the server: (base step, bars, those not whole)
pub fn served(coin: &str, iv: i64) -> net::Res<(f64, HashMap<i64, Rec>, HashSet<i64>, i64)> {
    let name = match iv { 60_000 => "1m", 300_000 => "5m", 900_000 => "15m", 3_600_000 => "1h", _ => return Err("el servidor solo da 1m, 5m, 15m y 1h".into()) };
    let ask = |q: String| net::served(&format!("/footprint?coin={coin}&{q}"));
    let (d, last) = (ask(format!("interval={name}&bars=200"))?, ask("interval=1m&bars=1".into())?);
    let base = net::num(&d["base_tick"]);
    let rows = d["bars"].as_array().filter(|b| !b.is_empty() && base > 0.0).ok_or("sin barras")?;
    let (mut recs, mut part) = (HashMap::new(), HashSet::new());
    let t = |b: &Value| b["t"].as_i64().unwrap_or(0);
    for b in rows {
        let mut r = Rec::default();
        for l in b["levels"].as_array().into_iter().flatten() {
            let (s, y) = (net::num(&l["sell"]), net::num(&l["buy"]));
            r.lv.insert((net::num(&l["px"]) / base).round() as i64, [s, y]);
            r.v += s + y;
            r.d += y - s;
        }
        if b["partial"] == true { part.insert(t(b)); }
        recs.insert(t(b), r);
    }
    let end = last["bars"].as_array().and_then(|b| b.last()).map_or(t(&rows[rows.len() - 1]), t) + 60_000;
    Ok((base, recs, part, end))
}

/// Fills `f` until `stop`; `news` at each change
pub fn run(f: Shared, sym: String, bars: Vec<Bar>, stop: net::Stop, news: impl Fn() + Clone + Send + 'static) {
    let (venue, t) = net::parse(&sym);
    let iv = f.lock().unwrap().iv;
    let say = { let (f, news) = (f.clone(), news.clone()); move |s: String| { f.lock().unwrap().info = s; news(); } };
    if iv > MAX_IV { return say("solo con velas de hasta 1d".into()); }
    if venue == net::Venue::Hl {
        say("cargando del servidor…".into());
        let mut got = served(&t, iv);
        for _ in 0..2 {
            if !got.as_ref().is_err_and(|e| e.contains("timeout") || e.contains("io:") || e.contains("onnect")) || stop.load(std::sync::atomic::Ordering::Relaxed) { break; }
            net::wait(&stop, 2000);
            got = served(&t, iv);
        }
        match got {
            Ok((base, recs, part, end)) => {
                let n = recs.len();
                {
                    let mut g = f.lock().unwrap();
                    (g.base, g.recs, g.srv_partial, g.last) = (base, recs, part, end);
                }
                say(format!("{n} velas del servidor y en vivo"));
            }
            Err(e) => {
                eprintln!("hyperv: footprint: {e}");
                let now = net::now_ms();
                { let mut g = f.lock().unwrap(); g.since = Some(now); g.last = now; }
                say(format!("en vivo desde las {}", &fmt::full_time(now, iv.min(60_000)).split(' ').next_back().unwrap_or("")));
            }
        }
        // each (re)connection begins with a hole
        let (a, b) = (f.clone(), f.clone());
        return net::live_trades(&sym, &stop, move || {
            let mut g = a.lock().unwrap();
            if g.gaps.last().is_none_or(|g| g.1.is_some()) { let l = g.last; g.gaps.push((l, None)); }
        }, move |tr| {
            { let mut g = b.lock().unwrap(); if let (Some(p), Some(t)) = (g.gaps.last_mut().filter(|g| g.1.is_none()), tr.first()) { p.1 = Some(t.0); } tr.iter().for_each(|t| g.add(t)); }
            news();
        });
    }
    {
        let (f, sym, stop, news) = (f.clone(), sym.clone(), stop.clone(), news.clone());
        let a = f.clone();
        std::thread::spawn(move || net::live_trades(&sym, &stop, move || {
            let mut g = a.lock().unwrap();
            if g.first_live.is_some() { let l = g.last; g.gaps.push((l, None)); }
        }, move |tr| {
            {
                let mut g = f.lock().unwrap();
                for t in tr.iter().filter(|t| t.4 > 0) {
                    if t.4 <= g.back_max { continue; }
                    if let Some(p) = g.gaps.last_mut().filter(|g| g.1.is_none()) { p.1 = Some(t.0); }
                    if g.first_live.is_none() { g.first_live = Some(t.4); }
                    g.add(t);
                }
            }
            news();
        }));
    }
    let n = ((40.0 * 9e5 / iv as f64).round() as usize).clamp(3, 60);
    let from = bars[bars.len().saturating_sub(n)..].first().map_or(net::now_ms(), |b| b.time);
    let (mut before, mut early) = (None, i64::MAX);
    const PAGES: usize = 30;
    for p in 1..=PAGES {
        if stop.load(std::sync::atomic::Ordering::Relaxed) { return; }
        let page = match net::trades(&sym, before) { Ok(p) if !p.is_empty() => p, Ok(_) => break, Err(e) => { eprintln!("hyperv: footprint: {e}"); break } };
        {
            let mut g = f.lock().unwrap();
            let lim = g.first_live.unwrap_or(i64::MAX);
            for t in page.iter().filter(|t| t.4 < lim) {
                g.back_max = g.back_max.max(t.4);
                early = early.min(t.0);
                g.add(t);
            }
            g.info = format!("leyendo operaciones… {p}/{PAGES}");
        }
        news();
        if page[0].0 < from || page[0].4 < 1000 { break; }
        before = Some(page[0].4);
    }
    if early == i64::MAX { return say("sin operaciones".into()); }
    // the oldest bar is not whole: out
    let cut = early.div_euclid(iv) * iv;
    let k = {
        let mut g = f.lock().unwrap();
        g.recs.retain(|t, _| *t > cut);
        g.since = Some(cut + iv);
        g.recs.len()
    };
    say(if k == 0 { format!("no caben {} de operaciones: prueba velas más cortas", "una vela entera") } else { format!("{k} velas con operaciones") });
}

/// Real trades and what comes out of them, to compare with hyperV's own code (tests/compare-foot.mjs)
pub fn dump(sym: &str, tf: &str, server: &str) -> Value {
    use serde_json::json;
    net::set_server(server);
    let iv = net::tf_ms(tf);
    let bars = net::bars(sym, tf, None, 200).unwrap_or_default();
    let f: Shared = Arc::new(Mutex::new(Foot::new(&bars, iv)));
    let stop: net::Stop = Default::default();
    { let (f, sym, bars, stop) = (f.clone(), sym.to_string(), bars.clone(), stop.clone()); std::thread::spawn(move || run(f, sym, bars, stop, || {})); }
    std::thread::sleep(std::time::Duration::from_secs(20));
    stop.store(true, std::sync::atomic::Ordering::Relaxed);
    let f = f.lock().unwrap();
    let m = f.mult();
    let recs: Vec<_> = f.recs.iter().map(|(t, r)| {
        let v = view(r, m, 0.7, 3.0).unwrap();
        json!({ "t": t, "v": r.v, "d": r.d, "partial": f.partial(*t), "lv": r.lv.iter().map(|(k, v)| json!([k, v])).collect::<Vec<_>>(),
            "levels": v.levels.iter().map(|l| json!([l.k, l.s, l.b])).collect::<Vec<_>>(), "poc": v.poc, "vah": v.vah, "val": v.val, "max": v.max, "maxVol": v.max_vol, "maxD": v.max_d,
            "buy": v.buy, "sell": v.sell, "stB": stacks(&v.buy, 3), "stS": stacks(&v.sell, 3) })
    }).collect();
    json!({ "info": f.info, "base": f.base, "target": f.target, "mult": m, "iv": iv, "recs": recs,
        "bars": bars.iter().map(|b| json!({ "time": b.time, "vol": b.vol, "high": b.high, "low": b.low, "close": b.close })).collect::<Vec<_>>() })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn small() {
        assert_eq!((step(0.012), step(26.0), step(700.0)), (0.01, 20.0, 1000.0));
        assert_eq!(stacks(&[1, 2, 3, 5, 6, 9, 10, 11, 12], 3), vec![(1, 3), (9, 12)]);
        assert_eq!((cell(0.25), cell(1234.0), cell(56.78)), (",250".into(), "1,2K".into(), "56,8".into()));
    }
    #[test]
    fn trades_make_bars() {
        let mut f = Foot { base: 1.0, iv: 60_000, ..Default::default() };
        for t in [(0, 10.2, 1.0, true, 1), (100, 10.9, 2.0, false, 2), (200, 11.0, 5.0, true, 3), (60_000, 9.0, 1.0, false, 4)] { f.add(&t); }
        let r = &f.recs[&0];
        assert_eq!((r.v, r.d, r.lv[&10], r.lv[&11]), (8.0, 4.0, [2.0, 1.0], [0.0, 5.0]));
        let v = view(r, 1, 0.7, 2.0).unwrap();
        assert_eq!((v.poc, v.vah, v.val, v.buy.clone(), v.sell.len()), (11, 11, 10, vec![11], 0));
    }
}
