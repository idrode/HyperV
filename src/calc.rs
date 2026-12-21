//! The indicators, pure: same results as hyperV's rsi-modificado.js and
//! liquidations.js (compared with `--dump`, see README).

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Bar {
    pub time: i64,
    pub open: f64,
    pub high: f64,
    pub low: f64,
    pub close: f64,
    pub vol: f64,
}

/// Bollinger's %B rescaled: 75 = upper band, 50 = middle, 25 = lower. NaN while unknown.
pub fn rsi_mod(bars: &[Bar], length: usize, mult: f64) -> Vec<f64> {
    (0..bars.len())
        .map(|i| {
            if i + 1 < length {
                return f64::NAN;
            }
            let w = &bars[i + 1 - length..=i];
            let mean = w.iter().map(|b| b.close).sum::<f64>() / length as f64;
            let var = w.iter().map(|b| (b.close - mean).powi(2)).sum::<f64>() / length as f64;
            let dev = mult * var.sqrt();
            if dev > 0.0 { (bars[i].close - (mean - dev)) / (2.0 * dev) * 50.0 + 25.0 } else { f64::NAN }
        })
        .collect()
}

/// Alive from bar `i` until before `end` (the bar that crosses it, or the number of bars).
#[derive(Clone, Copy, Debug)]
pub struct Level {
    pub i: usize,
    pub end: usize,
    pub y: f64,
    pub usd: f64,
}

const LEVS: [f64; 5] = [0.20, 0.10, 0.04, 0.02, 0.01];
pub const MA: usize = 60;

/// `oi`: open interest at each bar's close, if known.
pub fn liquidations(bars: &[Bar], oi: &[Option<f64>]) -> Vec<Level> {
    let n = bars.len();
    let mut out = Vec::new();
    let mut win = std::collections::VecDeque::new();
    let mut sum = 0.0;
    for i in 1..n {
        let (Some(a), Some(b)) = (oi[i - 1], oi[i]) else { continue };
        let d = b - a;
        win.push_back(d.abs());
        sum += d.abs();
        if win.len() > MA {
            sum -= win.pop_front().unwrap();
        }
        if win.len() < MA || d <= 0.0 {
            continue;
        }
        let ma = sum / MA as f64;
        let from = if d >= ma * 3.0 { 0 } else if d >= ma * 2.0 { 1 } else if d >= ma * 1.2 { 2 } else { continue };
        let k = &bars[i];
        let mid = (k.open + k.close + k.high + k.low) / 4.0;
        let usd = d * mid / (LEVS.len() - from) as f64;
        for pct in &LEVS[from..] {
            for s in [-1.0, 1.0] {
                let y = mid * (1.0 + s * pct);
                let end = (i..n).find(|&k| bars[k].high > y && bars[k].low < y).unwrap_or(n);
                out.push(Level { i, end, y, usd });
            }
        }
    }
    out
}

/// The heat map as a picture: a column per bar, a row per price strip (row 0 = the highest).
pub struct Heat {
    pub cols: usize,
    pub rows: usize,
    pub step: f64,
    /// price strip number of the lowest row
    pub low: i64,
    pub rgba: Vec<u8>,
    /// the last column, from the lowest row up: USD and colour position 0..1
    pub last: Vec<(f32, f32)>,
    /// time of the first column
    pub t0: i64,
    /// USD per cell, a column after another, from the lowest row up
    pub cells: Vec<f32>,
}

const MAX_ROWS: i64 = 1600;

pub fn heat(bars: &[Bar], levels: &[Level], strips: f64) -> Option<Heat> {
    let n = bars.len();
    if n == 0 || levels.is_empty() {
        return None;
    }
    let tail = &bars[n.saturating_sub(120)..];
    let hi = tail.iter().map(|b| b.high).fold(f64::MIN, f64::max);
    let lo = tail.iter().map(|b| b.low).fold(f64::MAX, f64::min);
    let step = (hi * 1.12 - lo * 0.88) / strips;
    if !(step > 0.0) {
        return None;
    }
    let row = |y: f64| (y / step).floor() as i64;
    let live = || levels.iter().filter(|l| l.end > l.i);
    // around the current price if there are too many
    let now = row(bars[n - 1].close);
    let low = live().map(|l| row(l.y)).min()?.max(now - MAX_ROWS / 2) - 1;
    let top = live().map(|l| row(l.y)).max()?.min(now + MAX_ROWS / 2) + 1;
    if top <= low {
        return None;
    }
    let rows = (top - low + 1) as usize;
    let mut born: Vec<Vec<usize>> = vec![vec![]; n + 1];
    let mut dead: Vec<Vec<usize>> = vec![vec![]; n + 1];
    for (k, l) in levels.iter().enumerate() {
        if l.end > l.i {
            born[l.i].push(k);
            dead[l.end].push(k);
        }
    }
    let mut sum = vec![(0f64, 0i32); rows];
    let mut cells = vec![0f32; n * rows];
    for i in 0..n {
        for (list, sign) in [(&dead[i], -1i32), (&born[i], 1)] {
            for &k in list {
                let r = row(levels[k].y) - low;
                for (j, w) in [0.2, 0.6, 0.2].iter().enumerate() {
                    let q = r + j as i64 - 1;
                    if q < 0 || q >= rows as i64 {
                        continue;
                    }
                    let c = &mut sum[q as usize];
                    c.0 += sign as f64 * w * levels[k].usd;
                    c.1 += sign;
                    if c.1 == 0 {
                        c.0 = 0.0;
                    }
                }
            }
        }
        for (c, s) in cells[i * rows..].iter_mut().zip(&sum) {
            *c = s.0.max(0.0) as f32;
        }
    }
    let mut some: Vec<f32> = cells.iter().copied().filter(|v| *v > 0.0).collect();
    if some.is_empty() {
        return None;
    }
    let q = ((some.len() - 1) as f64 * 0.995) as usize;
    let max = *some.select_nth_unstable_by(q, f32::total_cmp).1;
    let at = |v: f32| (v / max).min(1.0).powf(0.7);
    let lut: Vec<[u8; 4]> = (0..=255).map(|k| premul(palette(k as f32 / 255.0), 0.9)).collect();
    let mut rgba = vec![0u8; n * rows * 4];
    for i in 0..n {
        for r in 0..rows {
            let v = cells[i * rows + r];
            if v > 0.0 {
                let o = ((rows - 1 - r) * n + i) * 4;
                rgba[o..o + 4].copy_from_slice(&lut[(at(v) * 255.0) as usize]);
            }
        }
    }
    let last = cells[(n - 1) * rows..].iter().map(|v| (*v, if *v > 0.0 { at(*v) } else { 0.0 })).collect();
    Some(Heat { cols: n, rows, step, low, rgba, last, t0: bars[0].time, cells })
}

/// Little = barely there green; then blue, magenta, and white for the most.
pub fn palette(t: f32) -> [f32; 4] {
    const HOT: [(f32, [f32; 4]); 7] = [
        (0.0, [0., 200., 130., 0.0]),
        (0.15, [0., 200., 130., 0.05]),
        (0.35, [0., 190., 150., 0.16]),
        (0.52, [20., 130., 255., 0.38]),
        (0.68, [70., 90., 255., 0.62]),
        (0.84, [255., 0., 200., 0.88]),
        (1.0, [255., 255., 255., 1.0]),
    ];
    for w in HOT.windows(2) {
        let ((a, x), (b, y)) = (w[0], w[1]);
        if t <= b {
            let k = ((t - a) / (b - a)).clamp(0.0, 1.0);
            return std::array::from_fn(|i| x[i] + (y[i] - x[i]) * k);
        }
    }
    HOT[6].1
}

pub fn premul(c: [f32; 4], opacity: f32) -> [u8; 4] {
    let a = c[3] * opacity;
    [(c[0] * a) as u8, (c[1] * a) as u8, (c[2] * a) as u8, (a * 255.0) as u8]
}

#[cfg(test)]
mod tests {
    use super::*;
    fn flat(n: usize) -> Vec<Bar> {
        (0..n).map(|i| Bar { time: i as i64 * 60000, open: 100., high: 100.5, low: 99.5, close: 100., vol: 1. }).collect()
    }
    #[test]
    fn rsi_needs_its_length_and_movement() {
        let mut b = flat(25);
        assert!(rsi_mod(&b, 20, 2.0).iter().all(|v| v.is_nan()));
        b[24].close = 110.0;
        let v = rsi_mod(&b, 20, 2.0);
        assert!(v[23].is_nan() && v[24] > 75.0);
    }
    #[test]
    fn a_level_dies_when_crossed() {
        let mut b = flat(100);
        let mut oi: Vec<Option<f64>> = (0..100).map(|i| Some(1000.0 + (i % 2) as f64)).collect();
        for o in oi.iter_mut().skip(70) {
            *o = Some(2000.0);
        }
        b[80].high = 101.5; // crosses only the 1 % one above
        let l = liquidations(&b, &oi);
        assert_eq!(l.len(), 10);
        assert_eq!(l.iter().filter(|l| l.end == 80).count(), 1);
        assert_eq!(l.iter().filter(|l| l.end == 100).count(), 9);
        let h = heat(&b, &l, 400.0).unwrap();
        assert_eq!((h.cols, h.rgba.len()), (100, h.rows * 400));
        assert_eq!(h.cells[..70 * h.rows].iter().filter(|v| **v > 0.0).count(), 0);
        let total: f32 = h.last.iter().map(|v| v.0).sum();
        let want: f64 = l.iter().filter(|l| l.end == 100).map(|l| l.usd).sum();
        assert!((total as f64 - want).abs() / want < 1e-3);
    }
}
