//! Indicators for the chart, pure. Each one is built from a spec ("rsi:14",
//! "bb:20:2", "adx:14") into an `Ind`: lines to draw, over the price (overlay)
//! or in a pane of its own. The scripts (Rhai) will give the same `Ind`.

use crate::calc::Bar;

pub type Rgb = [u8; 3];

pub struct Line {
    pub name: String,
    pub colour: Rgb,
    /// one per bar; NaN while unknown
    pub vals: Vec<f64>,
    /// bars from zero instead of a line (MACD's histogram)
    pub hist: bool,
}

pub struct Ind {
    pub name: String,
    pub overlay: bool,
    pub lines: Vec<Line>,
    /// dashed horizontal lines of a pane (70, 30 of the RSI)
    pub levels: Vec<(f64, Rgb)>,
    /// fixed scale of a pane, else it follows what is on screen
    pub fixed: Option<(f64, f64)>,
    /// shade between two lines (their numbers) with this colour
    pub fill: Option<(usize, usize, Rgb)>,
}

const RED: Rgb = [244, 67, 54];
const BLUE: Rgb = [33, 150, 243];
const ORANGE: Rgb = [255, 152, 0];
const PURPLE: Rgb = [149, 117, 205];

/// "name:p1:p2" → the indicator, or None if the name is unknown. Missing or bad parameters take the default.
pub fn build(spec: &str, bars: &[Bar]) -> Option<Ind> {
    let mut p = spec.split(':');
    let name = p.next()?;
    let n: Vec<f64> = p.filter_map(|s| s.parse().ok()).collect();
    let len = |k: usize, d: usize| n.get(k).map_or(d, |v| (*v as usize).clamp(2, 500));
    Some(match name {
        "rsi" => rsi(bars, len(0, 14)),
        "bb" => bb(bars, len(0, 20), n.get(1).copied().filter(|m| *m > 0.0).unwrap_or(2.0)),
        "adx" => adx(bars, len(0, 14)),
        _ => return None,
    })
}

pub fn rsi(bars: &[Bar], n: usize) -> Ind {
    let mut out = vec![f64::NAN; bars.len()];
    if bars.len() > n {
        let ch = |i: usize| bars[i].close - bars[i - 1].close;
        let (mut up, mut dn) = (0.0, 0.0);
        for i in 1..=n {
            up += ch(i).max(0.0);
            dn += (-ch(i)).max(0.0);
        }
        (up, dn) = (up / n as f64, dn / n as f64);
        let at = |up: f64, dn: f64| if dn == 0.0 { if up == 0.0 { 50.0 } else { 100.0 } } else { 100.0 - 100.0 / (1.0 + up / dn) };
        out[n] = at(up, dn);
        for i in n + 1..bars.len() {
            up = (up * (n - 1) as f64 + ch(i).max(0.0)) / n as f64;
            dn = (dn * (n - 1) as f64 + (-ch(i)).max(0.0)) / n as f64;
            out[i] = at(up, dn);
        }
    }
    Ind {
        name: format!("RSI {n}"), overlay: false,
        lines: vec![Line { name: "RSI".into(), colour: PURPLE, vals: out, hist: false }],
        levels: vec![(70.0, [255, 107, 107]), (50.0, [148, 160, 155]), (30.0, [76, 175, 80])],
        fixed: Some((0.0, 100.0)), fill: None,
    }
}

/// Bands around the simple average, with the population deviation (as TradingView)
pub fn bb(bars: &[Bar], n: usize, mult: f64) -> Ind {
    let len = bars.len();
    let (mut up, mut mid, mut lo) = (vec![f64::NAN; len], vec![f64::NAN; len], vec![f64::NAN; len]);
    for i in (n.max(1) - 1)..len {
        let w = &bars[i + 1 - n..=i];
        let mean = w.iter().map(|b| b.close).sum::<f64>() / n as f64;
        let dev = mult * (w.iter().map(|b| (b.close - mean).powi(2)).sum::<f64>() / n as f64).sqrt();
        (up[i], mid[i], lo[i]) = (mean + dev, mean, mean - dev);
    }
    Ind {
        name: format!("BB {n} {mult}"), overlay: true,
        lines: vec![Line { name: "Sup".into(), colour: BLUE, vals: up, hist: false }, Line { name: "Media".into(), colour: ORANGE, vals: mid, hist: false }, Line { name: "Inf".into(), colour: BLUE, vals: lo, hist: false }],
        levels: vec![], fixed: None, fill: Some((0, 2, BLUE)),
    }
}

/// ADX and the directional lines +DI, −DI (Wilder)
pub fn adx(bars: &[Bar], n: usize) -> Ind {
    let len = bars.len();
    let (mut adx, mut plus, mut minus) = (vec![f64::NAN; len], vec![f64::NAN; len], vec![f64::NAN; len]);
    if len > 2 * n {
        let k = n as f64;
        let (mut tr, mut pd, mut md) = (0.0, 0.0, 0.0);
        let mut dx = vec![f64::NAN; len];
        for i in 1..len {
            let (b, p) = (&bars[i], &bars[i - 1]);
            let t = (b.high - b.low).max((b.high - p.close).abs()).max((b.low - p.close).abs());
            let (u, d) = (b.high - p.high, p.low - b.low);
            let (up, dn) = (if u > d && u > 0.0 { u } else { 0.0 }, if d > u && d > 0.0 { d } else { 0.0 });
            if i <= n {
                (tr, pd, md) = (tr + t, pd + up, md + dn);
            } else {
                (tr, pd, md) = (tr - tr / k + t, pd - pd / k + up, md - md / k + dn);
            }
            if i >= n {
                let (p, m) = if tr > 0.0 { (100.0 * pd / tr, 100.0 * md / tr) } else { (0.0, 0.0) };
                (plus[i], minus[i]) = (p, m);
                dx[i] = if p + m > 0.0 { 100.0 * (p - m).abs() / (p + m) } else { 0.0 };
            }
        }
        // ADX: the average of the first n DX, then smoothed
        let mut a = dx[n..2 * n].iter().sum::<f64>() / k;
        adx[2 * n - 1] = a;
        for i in 2 * n..len {
            a = (a * (k - 1.0) + dx[i]) / k;
            adx[i] = a;
        }
    }
    Ind {
        name: format!("ADX {n}"), overlay: false,
        lines: vec![Line { name: "ADX".into(), colour: RED, vals: adx, hist: false }, Line { name: "+DI".into(), colour: BLUE, vals: plus, hist: false }, Line { name: "−DI".into(), colour: ORANGE, vals: minus, hist: false }],
        levels: vec![(25.0, [148, 160, 155])], fixed: None, fill: None,
    }
}

/// CVDD over the price of Bitcoin in dollars: a floor that the price touches at the bottoms.
/// `days`: the CVDD of each day (00:00 UTC). A bar takes the last one known by its end;
/// nothing before the first day, nor when the last is over ten days old.
pub fn cvdd(bars: &[Bar], days: &[(i64, f64)], iv: i64) -> Ind {
    let vals = bars.iter().map(|b| {
        let end = b.time + iv - 1;
        match days[..days.partition_point(|d| d.0 <= end)].last() {
            Some(d) if end - d.0 < 10 * 86_400_000 => d.1,
            _ => f64::NAN,
        }
    }).collect();
    Ind {
        name: CVDD.into(), overlay: true,
        lines: vec![Line { name: CVDD.into(), colour: [255, 255, 255], vals, hist: false }],
        levels: vec![], fixed: None, fill: None,
    }
}
pub const CVDD: &str = "CVDD";
/// Without data: only its name in the legend, with the reason
pub fn empty(why: &str) -> Ind {
    Ind { name: format!("{CVDD}: {why}"), overlay: true, lines: vec![Line { name: CVDD.into(), colour: [255, 255, 255], vals: vec![], hist: false }], levels: vec![], fixed: None, fill: None }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bars(closes: &[f64]) -> Vec<Bar> {
        closes.iter().enumerate().map(|(i, c)| Bar { time: i as i64 * 60_000, open: *c, high: c + 1.0, low: c - 1.0, close: *c, vol: 1.0 }).collect()
    }

    #[test]
    fn rsi_known_values() {
        // Wilder's classic example (14): first RSI 70.46
        let c = [44.34, 44.09, 44.15, 43.61, 44.33, 44.83, 45.10, 45.42, 45.84, 46.08, 45.89, 46.03, 45.61, 46.28, 46.28, 46.00, 46.03, 46.41, 46.22, 45.64];
        let r = rsi(&bars(&c), 14);
        let v = &r.lines[0].vals;
        assert!(v[13].is_nan());
        assert!((v[14] - 70.46).abs() < 0.1, "{}", v[14]);
        assert!((v[15] - 66.25).abs() < 0.1, "{}", v[15]);
    }

    #[test]
    fn rsi_flat_and_rising() {
        let flat = rsi(&bars(&[5.0; 30]), 14);
        assert_eq!(flat.lines[0].vals[20], 50.0);
        let up = rsi(&bars(&(0..30).map(|i| i as f64).collect::<Vec<_>>()), 14);
        assert_eq!(up.lines[0].vals[20], 100.0);
    }

    #[test]
    fn bollinger_flat_has_no_width() {
        let b = bb(&bars(&[10.0; 30]), 20, 2.0);
        assert!(b.lines[0].vals[18].is_nan());
        assert_eq!((b.lines[0].vals[19], b.lines[1].vals[19], b.lines[2].vals[19]), (10.0, 10.0, 10.0));
        let w = bb(&bars(&[1.0, 3.0, 1.0, 3.0]), 4, 2.0);
        assert!((w.lines[0].vals[3] - 4.0).abs() < 1e-9 && (w.lines[2].vals[3] - 0.0).abs() < 1e-9);
    }

    #[test]
    fn adx_trend_is_strong() {
        let up = adx(&bars(&(0..80).map(|i| 100.0 + i as f64 * 2.0).collect::<Vec<_>>()), 14);
        let (a, p, m) = (up.lines[0].vals[79], up.lines[1].vals[79], up.lines[2].vals[79]);
        assert!(a > 80.0 && p > m && m < 5.0, "{a} {p} {m}");
        assert!(up.lines[0].vals[26].is_nan() && !up.lines[0].vals[27].is_nan());
        assert!(!up.lines[1].vals[14].is_nan() && up.lines[1].vals[13].is_nan());
    }

    #[test]
    fn cvdd_by_day() {
        const D: i64 = 86_400_000;
        let at = |t: i64, close: f64| Bar { time: t, open: close, high: close, low: close, close, vol: 1.0 };
        let days = [(10 * D, 100.0), (11 * D, 200.0)];
        // daily: before the first day nothing, each day its own, then the last one for ten days
        let v = cvdd(&[at(9 * D, 400.0), at(10 * D, 400.0), at(11 * D, 400.0), at(12 * D, 600.0), at(30 * D, 600.0)], &days, D).lines.remove(0).vals;
        assert!(v[0].is_nan() && v[4].is_nan());
        assert_eq!(v[1..4], [100.0, 200.0, 200.0]);
        // hourly bars: the day they are in; weekly: the last day inside
        assert_eq!(cvdd(&[at(11 * D - 3_600_000, 400.0), at(11 * D, 400.0)], &days, 3_600_000).lines[0].vals, [100.0, 200.0]);
        assert_eq!(cvdd(&[at(7 * D, 400.0)], &days, 7 * D).lines[0].vals, [200.0]);
    }

    #[test]
    fn specs() {
        let b = bars(&[1.0; 50]);
        assert_eq!(build("rsi", &b).unwrap().name, "RSI 14");
        assert_eq!(build("rsi:7", &b).unwrap().name, "RSI 7");
        assert!(build("nada", &b).is_none());
        assert!(build("bb:20:2", &b).unwrap().overlay);
    }
}
