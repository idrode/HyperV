//! The sums of the Hyperliquid views, pure. Ported from hyperV's app/hl/calc.js
//! (tests/compare-hl.mjs checks both against each other).
//! Everything about liquidations is an ESTIMATE: no exchange publishes them.

pub const PCTL_EXTREME: f64 = 95.0;
pub const PREMIUM_EXTREME: f64 = 5.0;
pub const WHALE_EXTREME: f64 = 65.0;
pub const LIQ_RATIO: f64 = 1.5;
pub const LIQ_ASYM: f64 = (LIQ_RATIO - 1.0) / (LIQ_RATIO + 1.0);

/// Price and open interest together: what the positions are doing. (label, tone)
pub fn regime(px: Option<f64>, oi: Option<f64>) -> (&'static str, i32) {
    match (px, oi) {
        (Some(p), Some(o)) if p.abs() >= 0.05 && o.abs() >= 0.10 => match (o > 0.0, p > 0.0) {
            (true, true) => ("Largos abriendo", 1),
            (true, false) => ("Cortos abriendo", -1),
            (false, true) => ("Cortos cerrando", 1),
            (false, false) => ("Largos cerrando", -1),
        },
        _ => ("", 0),
    }
}

pub fn percentile(hist: &[f64], v: f64) -> Option<f64> {
    if hist.len() < 72 {
        return None;
    }
    let less = hist.iter().filter(|h| **h < v).count() as f64;
    let eq = hist.iter().filter(|h| **h == v).count() as f64;
    Some((less + eq * 0.5) / hist.len() as f64 * 100.0)
}

pub fn activity(oi_pct: Option<f64>, vol_ratio: Option<f64>) -> &'static str {
    match (oi_pct, vol_ratio) {
        (None, _) => "—",
        (Some(o), _) if o.abs() < 0.5 => "—",
        (Some(o), _) if o < 0.0 => "Salida",
        (_, Some(v)) if v >= 1.3 => "Convicción",
        (_, Some(v)) if v <= 0.7 => "Silenciosa",
        _ => "Normal",
    }
}

#[derive(Clone, Copy, Default, Debug)]
pub struct Bucket { pub px: f64, pub long: f64, pub short: f64, pub whale: f64 }

/// (close, volume) of recent candles + usual leverages -> where they would be liquidated
pub fn liq_estimate(candles: &[(f64, f64)], oi: f64, mark: f64, whales: &[(f64, f64)], n: usize, range: f64) -> Vec<Bucket> {
    if n == 0 || !(mark > 0.0) || !(range > 0.0) {
        return vec![];
    }
    let (lo, hi) = (mark * (1.0 - range), mark * (1.0 + range));
    let step = (hi - lo) / n as f64;
    let mut b: Vec<Bucket> = (0..n).map(|i| Bucket { px: lo + step * (i as f64 + 0.5), ..Default::default() }).collect();
    let idx = |px: f64| (px >= lo && px < hi).then(|| (((px - lo) / step) as usize).min(n - 1));
    let tot: f64 = candles.iter().map(|c| c.0 * c.1).sum();
    if tot > 0.0 && oi > 0.0 {
        for &(c, v) in candles.iter().filter(|c| c.0 > 0.0) {
            let w = v * c / tot;
            for (lev, share) in [(5.0, 0.30), (10.0, 0.35), (20.0, 0.25), (40.0, 0.10)] {
                if let Some(i) = idx(c * (1.0 - 0.9 / lev)) { b[i].long += oi * w * share; }
                if let Some(i) = idx(c * (1.0 + 0.9 / lev)) { b[i].short += oi * w * share; }
            }
        }
    }
    for &(px, ntl) in whales {
        if let Some(i) = idx(px) { b[i].whale += ntl; }
    }
    b
}
/// What would be liquidated (below, above) the price
pub fn fuel(b: &[Bucket], mark: f64) -> Option<(f64, f64)> {
    if b.is_empty() || !(mark > 0.0) {
        return None;
    }
    Some(b.iter().fold((0.0, 0.0), |(d, u), x| if x.px < mark { (d + x.long + x.whale, u) } else { (d, u + x.short + x.whale) }))
}
pub fn asym(f: (f64, f64)) -> Option<f64> {
    (f.0 + f.1 > 0.0).then(|| (f.0 - f.1) / (f.0 + f.1))
}

/// Flat price while one side pushes: 1 buying absorbed (top), -1 selling absorbed (floor)
pub fn cvd_signal(delta: f64, px_pct: f64, min: f64) -> i32 {
    if px_pct.abs() > 0.15 || min <= 0.0 { 0 } else if delta >= min { 1 } else if delta <= -min { -1 } else { 0 }
}

#[derive(Default, Clone, Copy)]
pub struct Inputs { pub pctl: Option<f64>, pub premium: Option<f64>, pub whale_long: Option<f64>, pub fuel: Option<(f64, f64)>, pub cvd: Option<i32> }
#[derive(Default, Clone, Copy, PartialEq, Debug)]
pub struct Score { pub bear: i32, pub bull: i32, pub avail: i32 }
/// How many extremes point to each side
pub fn score(i: &Inputs) -> Score {
    let mut s = Score::default();
    // bear if the first holds, bull if the second does
    let mut add = |bear: bool, bull: bool| { s.avail += 1; if bear { s.bear += 1 } else if bull { s.bull += 1 } };
    if let Some(p) = i.pctl { add(p >= PCTL_EXTREME, p <= 100.0 - PCTL_EXTREME); }
    if let Some(p) = i.premium { add(p >= PREMIUM_EXTREME, p <= -PREMIUM_EXTREME); }
    if let Some(w) = i.whale_long { add(w <= 100.0 - WHALE_EXTREME, w >= WHALE_EXTREME); }
    if let Some((b, a)) = i.fuel { add(b > 0.0 && b >= a * LIQ_RATIO, a > 0.0 && a >= b * LIQ_RATIO); }
    if let Some(c) = i.cvd { add(c > 0, c < 0); }
    s
}
pub fn confluence(s: Score, asym: Option<f64>) -> Option<f64> {
    let a = asym.filter(|_| s.avail > 0)?;
    let net = s.bear - s.bull;
    let dir = if a >= LIQ_ASYM { 1 } else if a <= -LIQ_ASYM { -1 } else { 0 };
    Some(if net == 0 || dir == 0 || (net > 0) != (dir > 0) { 0.0 } else { (net.abs() as f64 + a.abs()) * net.signum() as f64 })
}

// ── Density of liquidation levels by jumps of the open interest (liq.pine) ──

const MA: usize = 60;
pub const DENS_MIN: usize = MA + 1;
const BINS: usize = 120;
#[derive(Clone, Copy)]
pub struct OiBar { pub o: f64, pub h: f64, pub l: f64, pub c: f64, pub oi: f64 }
pub struct Density { pub bins: Vec<(f64, f64, u32)>, pub alive: usize, pub odd: usize }

pub fn density(bars: &[OiBar]) -> Option<Density> {
    let n = bars.len();
    if n < DENS_MIN {
        return None;
    }
    let mut pre = vec![0.0; n];
    for i in 1..n { pre[i] = pre[i - 1] + (bars[i].oi - bars[i - 1].oi).abs(); }
    let mut lines: [std::collections::VecDeque<(usize, f64)>; 3] = Default::default();
    let mut odd = 0;
    for i in MA..n {
        let d = bars[i].oi - bars[i - 1].oi;
        if d <= 0.0 { continue; }
        let ma = (pre[i] - pre[i - MA]) / MA as f64;
        let tiers: &[f64] = if d >= ma * 3.0 { &[0.20, 0.10, 0.04, 0.02, 0.01] } else if d >= ma * 2.0 { &[0.10, 0.04, 0.02, 0.01] } else if d >= ma * 1.2 { &[0.04, 0.02, 0.01] } else { continue };
        odd += 1;
        let (b, a) = (bars[i], &mut lines[tiers.len() - 3]);
        let piv = (b.o + b.c + b.h + b.l) / 4.0;
        for p in tiers {
            for y in [piv * (1.0 - p), piv * (1.0 + p)] {
                if a.len() == 500 { a.pop_front(); }
                a.push_back((i, y));
            }
        }
    }
    let tail = &bars[n.saturating_sub(120)..];
    let hi = tail.iter().fold(f64::MIN, |m, b| m.max(b.h));
    let lo = tail.iter().fold(f64::MAX, |m, b| m.min(b.l));
    if !(lo > 0.0 && hi.is_finite()) {
        return None;
    }
    let r = hi / lo;
    let (top, low) = (hi * (1.0 + r / 10.0), lo * (1.0 - r / 10.0));
    let h = (top - low) / BINS as f64;
    let mut bins: Vec<(f64, f64, u32)> = (0..BINS).map(|j| (low + h * j as f64, low + h * (j + 1) as f64, 0)).collect();
    let mut alive = 0;
    for &(birth, y) in lines.iter().flatten() {
        if bars[birth..].iter().any(|b| b.h > y && b.l < y) { continue; }
        alive += 1;
        for b in bins.iter_mut().filter(|b| y >= b.0 && y <= b.1) { b.2 += 1; }
    }
    Some(Density { bins, alive, odd })
}
pub fn top_bins(d: &Density, mark: f64, n: usize) -> Vec<(f64, u32)> {
    let mut v: Vec<(f64, u32)> = d.bins.iter().filter(|b| b.2 > 0).map(|b| ((b.0 + b.1) / 2.0, b.2)).collect();
    v.sort_by(|a, b| b.1.cmp(&a.1).then((a.0 - mark).abs().total_cmp(&(b.0 - mark).abs())));
    v.truncate(n);
    v
}

/// Isolated margin, maintenance = 1 / (2 x highest leverage)
pub fn liq_price(entry: f64, lev: f64, max_lev: f64, long: bool) -> Option<f64> {
    if !(entry > 0.0 && lev > 0.0 && max_lev > 0.0) {
        return None;
    }
    let m = 1.0 / (2.0 * max_lev);
    let p = if long { entry * (1.0 - 1.0 / lev) / (1.0 - m) } else { entry * (1.0 + 1.0 / lev) / (1.0 + m) };
    (p > 0.0).then_some(p)
}

/// Rectangles (x, y, w, h) that fill w x h, areas as the weights (big ones
/// first), as square as they can be
pub fn treemap(weights: &[f64], w: f64, h: f64) -> Vec<[f64; 4]> {
    let total: f64 = weights.iter().sum();
    let mut out = Vec::with_capacity(weights.len());
    if !(total > 0.0 && w > 0.0 && h > 0.0) {
        return out;
    }
    let areas: Vec<f64> = weights.iter().map(|v| v / total * w * h).collect();
    let (mut x, mut y, mut w, mut h, mut i) = (0.0, 0.0, w, h, 0);
    while i < areas.len() {
        let side = f64::min(w, h).max(1e-9);
        let worst = |row: &[f64]| { let s: f64 = row.iter().sum(); let t = s / side; row.iter().map(|a| { let l = a / t; (l / t).max(t / l) }).fold(0.0, f64::max) };
        let mut n = 1;
        while i + n < areas.len() && worst(&areas[i..i + n + 1]) <= worst(&areas[i..i + n]) { n += 1; }
        let row = &areas[i..i + n];
        let t = row.iter().sum::<f64>() / side;
        let mut at = 0.0;
        for a in row {
            let l = a / t;
            out.push(if w < h { [x + at, y, l, t] } else { [x, y + at, t, l] });
            at += l;
        }
        if w < h { y += t; h -= t } else { x += t; w -= t }
        i += n;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn treemap_fills() {
        let v = treemap(&[9.0, 5.0, 3.0, 2.0, 1.0, 1.0, 0.5], 540.0, 900.0);
        assert_eq!(v.len(), 7);
        assert!((v.iter().map(|r| r[2] * r[3]).sum::<f64>() - 540.0 * 900.0).abs() < 1.0);
        for (i, a) in v.iter().enumerate() {
            assert!(a[0] >= -1e-6 && a[1] >= -1e-6 && a[0] + a[2] <= 540.001 && a[1] + a[3] <= 900.001);
            for b in &v[i + 1..] {
                let over = (a[0] + a[2]).min(b[0] + b[2]) - a[0].max(b[0]) > 0.01 && (a[1] + a[3]).min(b[1] + b[3]) - a[1].max(b[1]) > 0.01;
                assert!(!over);
            }
        }
    }
    #[test]
    fn regimes() {
        assert_eq!(regime(Some(1.0), Some(-1.0)).0, "Cortos cerrando");
        assert_eq!(regime(Some(0.01), Some(3.0)).0, "");
        assert_eq!(regime(None, Some(3.0)).0, "");
    }
}
