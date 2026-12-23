//! Indicators written by the user, in Rhai. The script sees the bars as
//! series (`open high low close volume hl2 hlc3 ohlc4`), which add, subtract,
//! multiply and divide among themselves and with numbers, and draws with
//! `plot`, `hline`… Example (Bollinger):
//!
//! ```text
//! indicator("Mi Bollinger", true);
//! let n = input("Periodo", 20);
//! let m = sma(close, n);
//! let d = stdev(close, n) * 2.0;
//! plot(m + d, "Sup", "#2196f3"); plot(m, "Media", "#ff9800"); plot(m - d, "Inf", "#2196f3");
//! fill_between(0, 2, "#2196f3");
//! ```

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

use rhai::{Array, Dynamic, Engine, EvalAltResult, Scope, FLOAT, INT};

use crate::calc::Bar;
use crate::draw::parse_hex;
use crate::ind::{Ind, Line, Rgb};

#[derive(Clone)]
pub struct Series(Arc<Vec<f64>>);
impl From<Vec<f64>> for Series {
    fn from(v: Vec<f64>) -> Self { Series(Arc::new(v)) }
}

type Res<T> = Result<T, Box<EvalAltResult>>;

// ── The maths, on plain vectors ─────────────────────────────────────────────

fn windows(v: &[f64], n: usize, f: impl Fn(&[f64]) -> f64) -> Vec<f64> {
    let n = n.max(1);
    (0..v.len()).map(|i| if i + 1 < n || v[i + 1 - n..=i].iter().any(|x| !x.is_finite()) { f64::NAN } else { f(&v[i + 1 - n..=i]) }).collect()
}
pub fn sma(v: &[f64], n: usize) -> Vec<f64> { windows(v, n, |w| w.iter().sum::<f64>() / w.len() as f64) }
pub fn stdev(v: &[f64], n: usize) -> Vec<f64> {
    windows(v, n, |w| { let m = w.iter().sum::<f64>() / w.len() as f64; (w.iter().map(|x| (x - m).powi(2)).sum::<f64>() / w.len() as f64).sqrt() })
}
pub fn highest(v: &[f64], n: usize) -> Vec<f64> { windows(v, n, |w| w.iter().copied().fold(f64::MIN, f64::max)) }
pub fn lowest(v: &[f64], n: usize) -> Vec<f64> { windows(v, n, |w| w.iter().copied().fold(f64::MAX, f64::min)) }
pub fn sum(v: &[f64], n: usize) -> Vec<f64> { windows(v, n, |w| w.iter().sum()) }
pub fn wma(v: &[f64], n: usize) -> Vec<f64> {
    windows(v, n, |w| { let d = (w.len() * (w.len() + 1) / 2) as f64; w.iter().enumerate().map(|(i, x)| x * (i + 1) as f64).sum::<f64>() / d })
}
/// Exponential average with `alpha`; it begins with the simple average of the first `n` known values
fn smooth(v: &[f64], n: usize, alpha: f64) -> Vec<f64> {
    let n = n.max(1);
    let mut out = vec![f64::NAN; v.len()];
    let (mut seed, mut got, mut prev) = (0.0, 0usize, f64::NAN);
    for (i, x) in v.iter().enumerate() {
        if !x.is_finite() { continue; }
        if prev.is_nan() {
            seed += x;
            got += 1;
            if got == n { prev = seed / n as f64; out[i] = prev; }
        } else {
            prev += alpha * (x - prev);
            out[i] = prev;
        }
    }
    out
}
pub fn ema(v: &[f64], n: usize) -> Vec<f64> { smooth(v, n, 2.0 / (n.max(1) as f64 + 1.0)) }
/// Wilder's average (RSI, ATR, ADX)
pub fn rma(v: &[f64], n: usize) -> Vec<f64> { smooth(v, n, 1.0 / n.max(1) as f64) }
pub fn change(v: &[f64], n: usize) -> Vec<f64> { (0..v.len()).map(|i| if i >= n { v[i] - v[i - n] } else { f64::NAN }).collect() }
pub fn shift(v: &[f64], n: usize) -> Vec<f64> { (0..v.len()).map(|i| if i >= n { v[i - n] } else { f64::NAN }).collect() }
pub fn rsi(v: &[f64], n: usize) -> Vec<f64> {
    let c = change(v, 1);
    let up = rma(&c.iter().map(|x| if x.is_finite() { x.max(0.0) } else { f64::NAN }).collect::<Vec<_>>(), n);
    let dn = rma(&c.iter().map(|x| if x.is_finite() { (-x).max(0.0) } else { f64::NAN }).collect::<Vec<_>>(), n);
    up.iter().zip(&dn).map(|(u, d)| if !u.is_finite() || !d.is_finite() { f64::NAN } else if *d == 0.0 { if *u == 0.0 { 50.0 } else { 100.0 } } else { 100.0 - 100.0 / (1.0 + u / d) }).collect()
}
fn true_range(b: &[Bar]) -> Vec<f64> {
    (0..b.len()).map(|i| if i == 0 { b[0].high - b[0].low } else { (b[i].high - b[i].low).max((b[i].high - b[i - 1].close).abs()).max((b[i].low - b[i - 1].close).abs()) }).collect()
}
fn cross(a: &[f64], b: &[f64], up: bool) -> Vec<f64> {
    (0..a.len().min(b.len())).map(|i| {
        if i == 0 || ![a[i], b[i], a[i - 1], b[i - 1]].iter().all(|x| x.is_finite()) { return f64::NAN; }
        let hit = if up { a[i - 1] <= b[i - 1] && a[i] > b[i] } else { a[i - 1] >= b[i - 1] && a[i] < b[i] };
        if hit { 1.0 } else { 0.0 }
    }).collect()
}
fn zip(a: &[f64], b: &[f64], f: impl Fn(f64, f64) -> f64) -> Series { a.iter().zip(b).map(|(x, y)| f(*x, *y)).collect::<Vec<_>>().into() }
fn each(a: &[f64], f: impl Fn(f64) -> f64) -> Series { a.iter().map(|x| f(*x)).collect::<Vec<_>>().into() }

// ── What the script leaves ──────────────────────────────────────────────────

#[derive(Default)]
struct Out {
    name: String,
    overlay: bool,
    lines: Vec<Line>,
    levels: Vec<(f64, Rgb)>,
    fixed: Option<(f64, f64)>,
    fill: Option<(usize, usize, Rgb)>,
    inputs: Vec<(String, f64)>,
    log: Vec<String>,
}

pub struct Run {
    pub ind: Ind,
    /// the `input(...)`s of the script and the values they had
    pub inputs: Vec<(String, f64)>,
    pub log: String,
}

const PALETTE: [Rgb; 6] = [[33, 150, 243], [255, 152, 0], [244, 67, 54], [76, 175, 80], [149, 117, 205], [255, 90, 216]];

fn colour(s: &str) -> Res<Rgb> { parse_hex(s).ok_or_else(|| format!("color no válido «{s}»: usa #rrggbb").into()) }

/// Run a script on the bars. `params`: values that replace the defaults of its `input`s, by name.
pub fn run(code: &str, bars: &[Bar], params: &HashMap<String, f64>) -> Result<Run, String> {
    let n = bars.len();
    let out = Rc::new(RefCell::new(Out { name: "Script".into(), ..Default::default() }));
    let params = Rc::new(params.clone());
    let mut e = Engine::new();
    e.set_max_operations(40_000_000);
    e.set_max_call_levels(48);
    e.set_max_expr_depths(64, 32);
    e.set_max_array_size(200_000);
    e.set_max_string_size(4_000);
    e.register_type_with_name::<Series>("Series");
    {
        let o = out.clone();
        e.on_print(move |s| { let mut o = o.borrow_mut(); if o.log.len() < 40 { o.log.push(s.to_string()); } });
        let o = out.clone();
        e.on_debug(move |s, _, _| { let mut o = o.borrow_mut(); if o.log.len() < 40 { o.log.push(s.to_string()); } });
    }

    // series: arithmetic with series and numbers, indexing
    let ops: [(&str, fn(f64, f64) -> f64); 4] = [("+", |a, b| a + b), ("-", |a, b| a - b), ("*", |a, b| a * b), ("/", |a, b| a / b)];
    for (name, f) in ops {
        e.register_fn(name, move |a: Series, b: Series| zip(&a.0, &b.0, f));
        e.register_fn(name, move |a: Series, b: FLOAT| each(&a.0, |x| f(x, b)));
        e.register_fn(name, move |a: FLOAT, b: Series| each(&b.0, |x| f(a, x)));
        e.register_fn(name, move |a: Series, b: INT| each(&a.0, |x| f(x, b as f64)));
        e.register_fn(name, move |a: INT, b: Series| each(&b.0, |x| f(a as f64, x)));
    }
    e.register_fn("-", |a: Series| each(&a.0, |x| -x));
    e.register_indexer_get(|s: &mut Series, i: INT| -> FLOAT {
        let k = if i < 0 { s.0.len() as INT + i } else { i };
        if k < 0 { f64::NAN } else { s.0.get(k as usize).copied().unwrap_or(f64::NAN) }
    });
    e.register_get("len", |s: &mut Series| s.0.len() as INT);
    e.register_fn("series", |a: Array| -> Series { a.iter().map(|d| d.as_float().ok().or_else(|| d.as_int().ok().map(|i| i as f64)).unwrap_or(f64::NAN)).collect::<Vec<_>>().into() });
    e.register_fn("to_array", |s: Series| -> Array { s.0.iter().map(|x| Dynamic::from_float(*x)).collect() });
    e.register_fn("is_na", |x: FLOAT| x.is_nan());

    // windows and averages
    let wins: [(&str, fn(&[f64], usize) -> Vec<f64>); 11] = [("sma", sma), ("ema", ema), ("rma", rma), ("wma", wma), ("stdev", stdev), ("highest", highest), ("lowest", lowest), ("sum", sum), ("change", change), ("shift", shift), ("rsi", rsi)];
    for (name, f) in wins {
        e.register_fn(name, move |s: Series, k: INT| -> Series { f(&s.0, k.clamp(0, 5000) as usize).into() });
    }
    e.register_fn("change", |s: Series| -> Series { change(&s.0, 1).into() });
    e.register_fn("abs", |s: Series| each(&s.0, f64::abs));
    e.register_fn("sqrt", |s: Series| each(&s.0, f64::sqrt));
    e.register_fn("ln", |s: Series| each(&s.0, f64::ln));
    e.register_fn("max", |a: Series, b: Series| zip(&a.0, &b.0, f64::max));
    e.register_fn("min", |a: Series, b: Series| zip(&a.0, &b.0, f64::min));
    e.register_fn("max", |a: Series, b: FLOAT| each(&a.0, |x| x.max(b)));
    e.register_fn("min", |a: Series, b: FLOAT| each(&a.0, |x| x.min(b)));
    e.register_fn("cross_over", |a: Series, b: Series| -> Series { cross(&a.0, &b.0, true).into() });
    e.register_fn("cross_under", |a: Series, b: Series| -> Series { cross(&a.0, &b.0, false).into() });
    e.register_fn("cross_over", |a: Series, b: FLOAT| -> Series { cross(&a.0, &vec![b; a.0.len()], true).into() });
    e.register_fn("cross_under", |a: Series, b: FLOAT| -> Series { cross(&a.0, &vec![b; a.0.len()], false).into() });
    let tr: Series = true_range(bars).into();
    {
        let t = tr.clone();
        e.register_fn("tr", move || t.clone());
        e.register_fn("atr", move |k: INT| -> Series { rma(&tr.0, k.clamp(1, 5000) as usize).into() });
    }

    // what it draws
    {
        let o = out.clone();
        e.register_fn("indicator", move |name: &str, overlay: bool| { let mut o = o.borrow_mut(); o.name = name.chars().take(40).collect(); o.overlay = overlay; });
        let (o, p) = (out.clone(), params.clone());
        e.register_fn("input", move |name: &str, d: INT| -> INT {
            let mut o = o.borrow_mut();
            let params = &p;
            let v = params.get(name).copied().unwrap_or(d as f64);
            o.inputs.push((name.to_string(), v));
            v.round() as INT
        });
        let (o, p) = (out.clone(), params.clone());
        e.register_fn("input", move |name: &str, d: FLOAT| -> FLOAT {
            let mut o = o.borrow_mut();
            let params = &p;
            let v = params.get(name).copied().unwrap_or(d);
            o.inputs.push((name.to_string(), v));
            v
        });
        let add = move |o: &Rc<RefCell<Out>>, s: &Series, title: &str, col: Option<&str>, hist: bool| -> Res<()> {
            let mut o = o.borrow_mut();
            if o.lines.len() >= 8 { return Err("como mucho 8 plot por script".into()); }
            let c = match col { Some(c) => colour(c)?, None => PALETTE[o.lines.len() % PALETTE.len()] };
            let mut vals = s.0.as_ref().clone();
            vals.resize(n, f64::NAN);
            o.lines.push(Line { name: title.chars().take(20).collect(), colour: c, vals, hist });
            Ok(())
        };
        for hist in [false, true] {
            let name = if hist { "plot_hist" } else { "plot" };
            let o1 = out.clone();
            e.register_fn(name, move |s: Series, t: &str, c: &str| add(&o1, &s, t, Some(c), hist));
            let o2 = out.clone();
            e.register_fn(name, move |s: Series, t: &str| add(&o2, &s, t, None, hist));
            let o3 = out.clone();
            e.register_fn(name, move |s: Series| add(&o3, &s, "", None, hist));
        }
        let o = out.clone();
        e.register_fn("hline", move |y: FLOAT, c: &str| -> Res<()> { let c = colour(c)?; o.borrow_mut().levels.push((y, c)); Ok(()) });
        let o = out.clone();
        e.register_fn("hline", move |y: FLOAT| o.borrow_mut().levels.push((y, [148, 160, 155])));
        let o = out.clone();
        e.register_fn("hline", move |y: INT, c: &str| -> Res<()> { let c = colour(c)?; o.borrow_mut().levels.push((y as f64, c)); Ok(()) });
        let o = out.clone();
        e.register_fn("hline", move |y: INT| o.borrow_mut().levels.push((y as f64, [148, 160, 155])));
        let o = out.clone();
        e.register_fn("scale", move |lo: FLOAT, hi: FLOAT| o.borrow_mut().fixed = Some((lo.min(hi), lo.max(hi))));
        let o = out.clone();
        e.register_fn("scale", move |lo: INT, hi: INT| o.borrow_mut().fixed = Some((lo.min(hi) as f64, lo.max(hi) as f64)));
        let o = out.clone();
        e.register_fn("fill_between", move |i: INT, j: INT, c: &str| -> Res<()> { let c = colour(c)?; o.borrow_mut().fill = Some((i.max(0) as usize, j.max(0) as usize, c)); Ok(()) });
    }

    let mut scope = Scope::new();
    let col = |f: &dyn Fn(&Bar) -> f64| -> Series { bars.iter().map(f).collect::<Vec<_>>().into() };
    for (name, s) in [("open", col(&|b| b.open)), ("high", col(&|b| b.high)), ("low", col(&|b| b.low)), ("close", col(&|b| b.close)), ("volume", col(&|b| b.vol)),
        ("hl2", col(&|b| (b.high + b.low) / 2.0)), ("hlc3", col(&|b| (b.high + b.low + b.close) / 3.0)), ("ohlc4", col(&|b| (b.open + b.high + b.low + b.close) / 4.0)),
        ("time", col(&|b| b.time as f64))] {
        scope.push_constant(name, s);
    }
    scope.push_constant("na", f64::NAN);
    scope.push_constant("bar_count", n as INT);

    let ast = e.compile(code).map_err(|er| format!("línea {}: {}", er.position().line().unwrap_or(0), er.err_type()))?;
    e.run_ast_with_scope(&mut scope, &ast).map_err(|er| match er.position().line() { Some(l) => format!("línea {l}: {}", strip(&er)), None => strip(&er) })?;
    drop(e);
    let o = Rc::try_unwrap(out).map_err(|_| "interno".to_string())?.into_inner();
    if o.lines.is_empty() { return Err("el script no dibuja nada: usa plot(serie, \"nombre\", \"#rrggbb\")".into()); }
    let fill = o.fill.filter(|f| f.0 < o.lines.len() && f.1 < o.lines.len());
    Ok(Run { ind: Ind { name: o.name, overlay: o.overlay, lines: o.lines, levels: o.levels, fixed: o.fixed, fill }, inputs: o.inputs, log: o.log.join("\n") })
}

/// The message of an error without the place (it goes apart, as the line)
fn strip(e: &EvalAltResult) -> String {
    let s = e.to_string();
    s.split(" (line").next().unwrap_or(&s).trim().to_string()
}

/// What a script of the library (and the editor's examples) looks like
pub const EXAMPLES: [(&str, &str); 4] = [
    ("Bollinger", "indicator(\"Mi Bollinger\", true);\nlet n = input(\"Periodo\", 20);\nlet k = input(\"Desviaciones\", 2.0);\nlet m = sma(close, n);\nlet d = stdev(close, n) * k;\nplot(m + d, \"Sup\", \"#2196f3\");\nplot(m, \"Media\", \"#ff9800\");\nplot(m - d, \"Inf\", \"#2196f3\");\nfill_between(0, 2, \"#2196f3\");\n"),
    ("MACD", "indicator(\"MACD\", false);\nlet rapida = input(\"Rápida\", 12);\nlet lenta = input(\"Lenta\", 26);\nlet senal = input(\"Señal\", 9);\nlet macd = ema(close, rapida) - ema(close, lenta);\nlet sig = ema(macd, senal);\nplot_hist(macd - sig, \"Histograma\", \"#94a09b\");\nplot(macd, \"MACD\", \"#2196f3\");\nplot(sig, \"Señal\", \"#ff9800\");\nhline(0);\n"),
    ("Cruce de medias", "indicator(\"Medias 20/50\", true);\nlet a = ema(close, input(\"Rápida\", 20));\nlet b = ema(close, input(\"Lenta\", 50));\nplot(a, \"Rápida\", \"#00ffb7\");\nplot(b, \"Lenta\", \"#ff6b6b\");\n"),
    ("Estocástico", "indicator(\"Estocástico\", false);\nlet n = input(\"Periodo\", 14);\nlet hh = highest(high, n);\nlet ll = lowest(low, n);\nlet k = (close - ll) / (hh - ll) * 100.0;\nplot(k, \"%K\", \"#2196f3\");\nplot(sma(k, 3), \"%D\", \"#ff9800\");\nhline(80, \"#ff6b6b\");\nhline(20, \"#4caf50\");\nscale(0, 100);\n"),
];

#[cfg(test)]
mod tests {
    use super::*;

    fn bars(closes: &[f64]) -> Vec<Bar> {
        closes.iter().enumerate().map(|(i, c)| Bar { time: i as i64 * 60_000, open: *c, high: c + 1.0, low: c - 1.0, close: *c, vol: 10.0 }).collect()
    }
    fn go(code: &str, b: &[Bar]) -> Result<Run, String> { run(code, b, &HashMap::new()) }
    fn bad(code: &str, b: &[Bar]) -> String { go(code, b).err().expect("should fail") }

    #[test]
    fn averages() {
        let v = [1.0, 2.0, 3.0, 4.0, 5.0];
        assert_eq!(sma(&v, 3)[2..], [2.0, 3.0, 4.0]);
        assert!(sma(&v, 3)[1].is_nan());
        let e = ema(&v, 3);
        assert_eq!(e[2], 2.0); // the seed: the simple average of the first 3
        assert_eq!(e[3], 3.0); // 2 + 0.5 × (4 − 2)
        assert_eq!(wma(&v, 3)[2], (1.0 + 4.0 + 9.0) / 6.0);
        assert_eq!(highest(&v, 2)[1..], [2.0, 3.0, 4.0, 5.0]);
    }

    #[test]
    fn rsi_matches_the_builtin() {
        let c: Vec<f64> = (0..60).map(|i| 100.0 + (i as f64 * 0.7).sin() * 5.0 + i as f64 * 0.1).collect();
        let a = rsi(&c, 14);
        let b = crate::ind::rsi(&bars(&c), 14);
        for i in 14..60 { assert!((a[i] - b.lines[0].vals[i]).abs() < 1e-9, "{i}: {} {}", a[i], b.lines[0].vals[i]); }
    }

    #[test]
    fn a_script_runs() {
        let b = bars(&(0..40).map(|i| 10.0 + i as f64).collect::<Vec<_>>());
        let r = go(crate::script::EXAMPLES[0].1, &b).unwrap();
        assert!(r.ind.overlay && r.ind.lines.len() == 3 && r.ind.fill == Some((0, 2, [33, 150, 243])));
        assert_eq!(r.inputs, vec![("Periodo".to_string(), 20.0), ("Desviaciones".to_string(), 2.0)]);
        // the same as the built-in one
        let want = crate::ind::bb(&b, 20, 2.0);
        for l in 0..3 { for i in 19..40 { assert!((r.ind.lines[l].vals[i] - want.lines[l].vals[i]).abs() < 1e-9); } }
        // other values for the inputs
        let r = run(crate::script::EXAMPLES[0].1, &b, &HashMap::from([("Periodo".to_string(), 5.0)])).unwrap();
        assert!(!r.ind.lines[1].vals[5].is_nan() && r.ind.lines[1].vals[3].is_nan());
    }

    #[test]
    fn examples_all_run() {
        let b = bars(&(0..200).map(|i| 100.0 + (i as f64 / 7.0).sin() * 10.0).collect::<Vec<_>>());
        for (name, code) in EXAMPLES { go(code, &b).unwrap_or_else(|e| panic!("{name}: {e}")); }
    }

    #[test]
    fn mistakes_are_said() {
        let b = bars(&[1.0; 30]);
        assert!(bad("let x = ;", &b).starts_with("línea 1"));
        assert!(bad("plot(close, \"a\", \"rojo\");", &b).contains("color"));
        assert!(bad("let x = 1;", &b).contains("no dibuja"));
        assert!(bad("plot(nada(close));", &b).contains("nada"));
        let e = bad("let i = 0; loop { i += 1; }", &b);
        assert!(e.to_lowercase().contains("operations") || e.to_lowercase().contains("operaci"), "{e}");
    }

    #[test]
    fn loops_and_indexing() {
        let b = bars(&[1.0, 2.0, 3.0, 4.0]);
        let r = go("let o = []; for i in 0..close.len { o.push(close[i] * 2.0 + close[-1]); } plot(series(o), \"x\"); print(close[0]); print(2 * close);", &b).unwrap();
        assert_eq!(r.ind.lines[0].vals, vec![6.0, 8.0, 10.0, 12.0]);
        assert!(r.log.starts_with("1.0"));
    }
}
