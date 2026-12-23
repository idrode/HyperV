//! What the user draws on the chart: trend lines, rays, rectangles, Fibonacci…
//! A point is (time, price), not a place on the screen, so the drawing stays
//! where it is when the bar size changes. Saved by symbol in
//! ~/.config/hyperv-nativa/drawings.json.

use std::path::PathBuf;

use serde_json::{json, Value};

pub const FIB: [f64; 7] = [0.0, 0.236, 0.382, 0.5, 0.618, 0.786, 1.0];
pub const COLOURS: [[u8; 3]; 7] = [[33, 150, 243], [0, 255, 183], [255, 107, 107], [255, 209, 102], [255, 90, 216], [149, 117, 205], [228, 232, 230]];

#[derive(Clone, Debug, PartialEq)]
pub struct Drawing {
    /// trend, ray, line, hline, vline, rect, fib
    pub kind: String,
    pub pts: Vec<(i64, f64)>,
    pub colour: [u8; 3],
}

/// Points a tool needs; 0 if there is no such tool
pub fn need(kind: &str) -> usize {
    match kind {
        "hline" | "vline" => 1,
        "trend" | "ray" | "line" | "rect" | "fib" => 2,
        _ => 0,
    }
}

type P = (f64, f64);

/// How far `p` is from the segment a-b (to infinity past b for a ray, past both for a line)
fn to_line(p: P, a: P, b: P, before: bool, after: bool) -> f64 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let l2 = dx * dx + dy * dy;
    if l2 < 1e-9 { return (p.0 - a.0).hypot(p.1 - a.1); }
    let mut t = ((p.0 - a.0) * dx + (p.1 - a.1) * dy) / l2;
    if !before { t = t.max(0.0); }
    if !after { t = t.min(1.0); }
    (p.0 - (a.0 + t * dx)).hypot(p.1 - (a.1 + t * dy))
}

/// Distance from `p` to the drawing already placed on the screen (`s`: its points). `plot` is the width of the pane.
pub fn distance(kind: &str, s: &[P], p: P, plot: f64) -> f64 {
    match (kind, s) {
        ("hline", [a]) => (p.1 - a.1).abs(),
        ("vline", [a]) => (p.0 - a.0).abs(),
        ("trend", [a, b]) => to_line(p, *a, *b, false, false),
        ("ray", [a, b]) => to_line(p, *a, *b, false, true),
        ("line", [a, b]) => to_line(p, *a, *b, true, true),
        ("rect", [a, b]) => {
            let (x0, x1, y0, y1) = (a.0.min(b.0), a.0.max(b.0), a.1.min(b.1), a.1.max(b.1));
            if p.0 >= x0 && p.0 <= x1 && p.1 >= y0 && p.1 <= y1 { return 0.0; }
            (p.0 - p.0.clamp(x0, x1)).hypot(p.1 - p.1.clamp(y0, y1))
        }
        ("fib", [a, b]) => {
            let (x0, x1) = (a.0.min(b.0), a.0.max(b.0).max(plot));
            FIB.iter().map(|f| {
                let y = b.1 + (a.1 - b.1) * f;
                (p.0 - p.0.clamp(x0, x1)).hypot(p.1 - y)
            }).fold(f64::MAX, f64::min)
        }
        _ => f64::MAX,
    }
}

fn path() -> PathBuf {
    let base = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config"));
    base.join("hyperv-nativa/drawings.json")
}

fn hex(c: [u8; 3]) -> String { format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2]) }
pub fn parse_hex(s: &str) -> Option<[u8; 3]> {
    let s = s.strip_prefix('#')?;
    if s.len() != 6 { return None; }
    let v = u32::from_str_radix(s, 16).ok()?;
    Some([(v >> 16) as u8, (v >> 8) as u8, v as u8])
}

fn read() -> serde_json::Map<String, Value> {
    std::fs::read_to_string(path()).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()).and_then(|v| match v { Value::Object(m) => Some(m), _ => None }).unwrap_or_default()
}

pub fn load(symbol: &str) -> Vec<Drawing> {
    let all = read();
    let Some(list) = all.get(symbol).and_then(Value::as_array) else { return vec![] };
    list.iter().filter_map(|d| {
        let kind = d["k"].as_str()?.to_string();
        let pts: Vec<(i64, f64)> = d["p"].as_array()?.iter().filter_map(|p| Some((p[0].as_i64()?, p[1].as_f64()?))).collect();
        (need(&kind) > 0 && pts.len() == need(&kind)).then(|| Drawing { kind, pts, colour: d["c"].as_str().and_then(parse_hex).unwrap_or(COLOURS[0]) })
    }).collect()
}

pub fn save(symbol: &str, list: &[Drawing]) {
    let mut all = read();
    if list.is_empty() {
        all.remove(symbol);
    } else {
        all.insert(symbol.to_string(), Value::Array(list.iter().map(|d| json!({ "k": d.kind, "p": d.pts.iter().map(|p| json!([p.0, p.1])).collect::<Vec<_>>(), "c": hex(d.colour) })).collect()));
    }
    let p = path();
    if let Some(dir) = p.parent() { let _ = std::fs::create_dir_all(dir); }
    let tmp = p.with_extension("tmp");
    if std::fs::write(&tmp, Value::Object(all).to_string()).is_ok() { let _ = std::fs::rename(&tmp, &p); }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distances() {
        let (a, b) = ((0.0, 0.0), (10.0, 0.0));
        assert_eq!(distance("trend", &[a, b], (5.0, 3.0), 100.0), 3.0);
        assert_eq!(distance("trend", &[a, b], (13.0, 4.0), 100.0), 5.0); // past the end: to the end
        assert_eq!(distance("ray", &[a, b], (13.0, 4.0), 100.0), 4.0);   // the ray goes on
        assert_eq!(distance("ray", &[a, b], (-3.0, 4.0), 100.0), 5.0);   // but not backwards
        assert_eq!(distance("line", &[a, b], (-30.0, 4.0), 100.0), 4.0);
        assert_eq!(distance("hline", &[(0.0, 7.0)], (50.0, 10.0), 100.0), 3.0);
        assert_eq!(distance("vline", &[(7.0, 0.0)], (10.0, 99.0), 100.0), 3.0);
        assert_eq!(distance("rect", &[a, (10.0, 10.0)], (5.0, 5.0), 100.0), 0.0);
        assert_eq!(distance("rect", &[a, (10.0, 10.0)], (13.0, 14.0), 100.0), 5.0);
        // the level 0.5 of a 0..100 fib is at y 50 and goes to the right edge
        assert_eq!(distance("fib", &[(0.0, 100.0), (10.0, 0.0)], (90.0, 53.0), 100.0), 3.0);
    }

    #[test]
    fn colours() {
        assert_eq!(parse_hex("#00ffb7"), Some([0, 255, 183]));
        assert_eq!(parse_hex("00ffb7"), None);
        assert_eq!(hex([0, 255, 183]), "#00ffb7");
    }
}
