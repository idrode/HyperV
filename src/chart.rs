//! `Chart`, the QML item: keeps the bars, the view (which bars, which
//! prices) and builds what the GPU draws. Texts go to QML in `scene` (JSON).

use std::collections::HashMap;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::QString;
use serde_json::json;

use crate::calc::{self, Bar, Heat};
use crate::draw::{self, Drawing};
use crate::foot::{self, Foot};
use crate::ind::{self, Ind};
use crate::{fmt, net, onchain, script};

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("meshitem.h");
        type MeshItem;
    }

    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[base = MeshItem]
        #[qproperty(bool, loading)]
        #[qproperty(QString, error)]
        /// what is written over the drawing: axes, last price, crosshair, legend
        #[qproperty(QString, scene)]
        #[qproperty(f64, axis_width, cxx_name = "axisWidth")]
        #[qproperty(bool, crosshair)]
        /// prices set by hand (false: they follow the bars on screen)
        #[qproperty(bool, manual)]
        /// the drawing tool chosen ("" none), a drawing selected, a tool waiting for its second point
        #[qproperty(QString, tool)]
        #[qproperty(bool, selected)]
        #[qproperty(bool, pending)]
        type Chart = super::ChartRust;

        #[qinvokable]
        fn open(self: Pin<&mut Chart>, symbol: &QString, tf: &QString);
        /// stop the live data (app out of sight) and take it up again
        #[qinvokable]
        fn pause(self: Pin<&mut Chart>);
        #[qinvokable]
        fn resume(self: Pin<&mut Chart>);
        #[qinvokable]
        fn show(self: Pin<&mut Chart>, volume: bool, rsi: bool, liq: bool, oi: bool, delta: bool);
        /// "" (candles), "bidask", "delta" or "volume"
        #[qinvokable]
        fn footprint(self: Pin<&mut Chart>, mode: &QString);
        #[qinvokable]
        #[cxx_name = "pickTool"]
        fn pick_tool(self: Pin<&mut Chart>, kind: &QString);
        /// a finger down at x, y: true if it is for drawing (a new one, or moving the selected)
        #[qinvokable]
        fn press(self: Pin<&mut Chart>, x: f64, y: f64) -> bool;
        #[qinvokable]
        fn drag(self: Pin<&mut Chart>, x: f64, y: f64);
        #[qinvokable]
        fn release(self: Pin<&mut Chart>);
        /// a tap: select the drawing there (or none)
        #[qinvokable]
        fn choose(self: Pin<&mut Chart>, x: f64, y: f64);
        #[qinvokable]
        #[cxx_name = "removeSelected"]
        fn remove_selected(self: Pin<&mut Chart>);
        #[qinvokable]
        #[cxx_name = "clearDrawings"]
        fn clear_drawings(self: Pin<&mut Chart>);
        #[qinvokable]
        #[cxx_name = "paintSelected"]
        fn paint_selected(self: Pin<&mut Chart>, colour: &QString);
        /// the scripts the user wrote, JSON [{id, code, params}]; they are on the chart as "s:id"
        #[qinvokable]
        #[cxx_name = "setScripts"]
        fn set_scripts(self: Pin<&mut Chart>, json: &QString);
        /// runs a script on the bars now: JSON {error, log, inputs, name, overlay}
        #[qinvokable]
        fn trial(self: &Chart, code: &QString, params: &QString) -> QString;
        /// [[name, code]] of the examples
        #[qinvokable]
        fn examples(self: &Chart) -> QString;
        /// the indicators on the chart, by spec: "rsi:14,bb:20:2,adx:14"
        #[qinvokable]
        fn indicators(self: Pin<&mut Chart>, specs: &QString);
        #[qinvokable]
        fn pan(self: Pin<&mut Chart>, dx: f64, dy: f64) -> bool;
        #[qinvokable]
        fn zoom(self: Pin<&mut Chart>, factor: f64, x: f64);
        #[qinvokable]
        #[cxx_name = "zoomPrice"]
        fn zoom_price(self: Pin<&mut Chart>, factor: f64);
        /// logarithmic prices, in bars of a day or more
        #[qinvokable]
        #[cxx_name = "setLog"]
        fn set_log(self: Pin<&mut Chart>, on: bool);
        #[qinvokable]
        #[cxx_name = "autoPrice"]
        fn auto_price(self: Pin<&mut Chart>);
        #[qinvokable]
        #[cxx_name = "goLive"]
        fn go_live(self: Pin<&mut Chart>);
        /// lines at these prices (alerts), "1,2.5"
        #[qinvokable]
        fn marks(self: Pin<&mut Chart>, prices: &QString);
        #[qinvokable]
        fn cross(self: Pin<&mut Chart>, x: f64, y: f64);
        #[qinvokable]
        #[cxx_name = "clearCross"]
        fn clear_cross(self: Pin<&mut Chart>);
        /// the countdown of the bar
        #[qinvokable]
        fn tick(self: Pin<&mut Chart>);
        #[qinvokable]
        #[cxx_override]
        fn rebuild(self: Pin<&mut Chart>);
        #[qinvokable]
        #[cxx_name = "isOnScreen"]
        fn is_on_screen(self: &Chart) -> bool;
    }

    unsafe extern "RustQt" {
        #[inherit]
        #[cxx_name = "setMesh"]
        fn set_mesh(self: Pin<&mut Chart>, v: &[u8]);
        #[inherit]
        #[cxx_name = "setText"]
        fn set_text(self: Pin<&mut Chart>, v: &[u8]);
        #[inherit]
        #[cxx_name = "setHeat"]
        fn set_heat(self: Pin<&mut Chart>, w: i32, h: i32, px: &[u8]);
        #[inherit]
        #[cxx_name = "setHeatRect"]
        fn set_heat_rect(self: Pin<&mut Chart>, x: f64, y: f64, w: f64, h: f64, sx: f64, sy: f64, sw: f64, sh: f64);
        #[inherit]
        fn dpr(self: &Chart) -> f64;
        #[inherit]
        #[cxx_name = "onScreen"]
        fn on_screen(self: &Chart) -> bool;
        #[inherit]
        fn width(self: &Chart) -> f64;
        #[inherit]
        fn height(self: &Chart) -> f64;
        #[inherit]
        fn polish(self: Pin<&mut Chart>);
    }

    impl cxx_qt::Threading for Chart {}
}

const TIME_H: f64 = 26.0; // the time axis
const MAX_BARS: usize = 20_000;
const BARS_KEEP: f64 = 0.4;

pub struct ChartRust {
    loading: bool,
    error: QString,
    scene: QString,
    axis_width: f64,
    crosshair: bool,
    manual: bool,
    tool: QString,
    selected: bool,
    pending: bool,

    drawings: Vec<Drawing>,
    sel: Option<usize>,
    grab: Option<Grab>,
    last_px: (f64, f64),
    /// width and height of the price pane as last drawn
    geom: (f64, f64),

    symbol: String,
    tf: String,
    iv: i64,
    /// counts the markets opened: what a thread of an older one sends is dropped
    gen: u64,
    stop: net::Stop,
    bars: Vec<Bar>,
    rsi: Vec<f64>,
    specs: Vec<String>,
    inds: Vec<Ind>,
    /// id → (code, values of its inputs)
    scripts: HashMap<String, (String, HashMap<String, f64>)>,
    /// what went wrong in the scripts on the chart
    errs: Vec<String>,
    paging: bool,
    whole: bool,

    /// bar number (with decimals) at the right end, and px per bar
    right: f64,
    bw: f64,
    /// prices at the bottom and the top of the pane
    lo: f64,
    hi: f64,
    cross: Option<(f64, f64)>,
    marks: Vec<f64>,

    vol_on: bool,
    rsi_on: bool,
    liq_on: bool,
    liq_stop: net::Stop,
    liq_note: String,
    oi: HashMap<i64, f64>,
    heat: Option<Heat>,
    heat_busy: bool,
    heat_dirty: bool,
    heat_at: i64,
    mesh: Vec<u8>,
    text: Vec<u8>,

    /// from the user's server (Hyperliquid): open interest, and dollars bought minus sold
    srv: [Srv; 2],
    srv_stop: net::Stop,
    foot_mode: String,
    foot: Option<foot::Shared>,
    foot_stop: net::Stop,

    /// Bitcoin's CVDD by day, and why there is none ("": there is)
    chain: onchain::Data,
    cvdd_note: String,
    cvdd_stop: net::Stop,
    /// logarithmic prices, asked for (see `log_on`)
    log: bool,
}

/// What a finger holds: a point being placed (`second`: it is the second tap of a tool),
/// a point of the selected one, or all of it. `start`: where the finger went down; `orig`: the points then, on the screen.
struct Grab { kind: GrabKind, start: (f64, f64), orig: Vec<(f64, f64)> }
#[derive(Clone, Copy, PartialEq)]
enum GrabKind { Create(usize, bool), Point(usize), Body }

#[derive(Default)]
struct Srv {
    on: bool,
    /// by minute
    raw: Vec<(i64, f64)>,
    /// by bar time
    bars: HashMap<i64, f64>,
    note: String,
}
/// What has been read of each coin, for a change of bar size: (path, coin) -> rows
static READ: std::sync::Mutex<Option<HashMap<(usize, String), Vec<(i64, f64)>>>> = std::sync::Mutex::new(None);

impl Default for ChartRust {
    fn default() -> Self {
        ChartRust {
            loading: false, error: QString::default(), scene: QString::from("{}"), axis_width: 70.0, crosshair: false, manual: false,
            tool: QString::default(), selected: false, pending: false, drawings: vec![], sel: None, grab: None, last_px: (0.0, 0.0), geom: (1.0, 1.0),
            symbol: String::new(), tf: String::new(), iv: 60_000, gen: 0, stop: Default::default(), bars: vec![], rsi: vec![], specs: vec![], inds: vec![], scripts: HashMap::new(), errs: vec![], paging: false, whole: false,
            right: 0.0, bw: 8.0, lo: 0.0, hi: 1.0, cross: None, marks: vec![],
            vol_on: true, rsi_on: false, liq_on: false, liq_stop: Default::default(), liq_note: String::new(), oi: HashMap::new(),
            heat: None, heat_busy: false, heat_dirty: false, heat_at: 0, mesh: vec![], text: vec![],
            srv: Default::default(), srv_stop: Default::default(), foot_mode: String::new(), foot: None, foot_stop: Default::default(),
            chain: Default::default(), cvdd_note: String::new(), cvdd_stop: Default::default(), log: false,
        }
    }
}
impl Drop for ChartRust {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        self.liq_stop.store(true, Ordering::Relaxed);
        self.srv_stop.store(true, Ordering::Relaxed);
        self.foot_stop.store(true, Ordering::Relaxed);
        self.cvdd_stop.store(true, Ordering::Relaxed);
    }
}

impl ChartRust {
    /// Adds or replaces bars (both lists in time order), and keeps the view where it was
    fn merge(&mut self, new: Vec<Bar>) {
        let (Some(first), Some(end)) = (new.first().copied(), new.last().copied()) else { return };
        let n = self.bars.len();
        if n == 0 {
            self.right = new.len() as f64 + self.ahead();
            self.bars = new;
        } else if self.bars[n - 1].time < first.time - self.iv {
            // a hole in between: it was away too long
            self.right = new.len() as f64 + self.ahead();
            self.bars = new;
            self.whole = false;
        } else {
            let before = self.bars.partition_point(|b| b.time < first.time);
            let after = self.bars.partition_point(|b| b.time <= end.time);
            let live = self.right > n as f64 - 1.0;
            let older = new.partition_point(|b| b.time < self.bars[0].time);
            self.bars.splice(before..after, new);
            let added = self.bars.len() - n - older;
            self.right += older as f64 + if live { added as f64 } else { 0.0 };
        }
        self.rsi = calc::rsi_mod(&self.bars, 20, 2.0);
        self.calc_inds();
        if self.bars.len() != n { self.fold(); }
    }
    /// The server's rows, by bar: the last open interest, the sum of the deltas
    fn fold(&mut self) {
        let bars = &self.bars;
        for (k, s) in self.srv.iter_mut().enumerate() {
            s.bars.clear();
            if !s.on || bars.is_empty() { continue; }
            for (t, v) in &s.raw {
                let i = bars.partition_point(|b| b.time <= *t);
                if i == 0 || *t >= bars[i - 1].time + self.iv { continue; }
                let e = s.bars.entry(bars[i - 1].time).or_insert(0.0);
                if k == 0 { *e = *v } else { *e += *v }
            }
        }
    }
    /// bar number (centre of the bar at each whole number) of a time, also beyond the first and last bars
    fn t2i(&self, t: i64) -> f64 {
        let n = self.bars.len();
        if n == 0 { return 0.0; }
        let (f, l) = (self.bars[0].time, self.bars[n - 1].time);
        if t <= f { return (t - f) as f64 / self.iv as f64; }
        if t >= l { return (n - 1) as f64 + (t - l) as f64 / self.iv as f64; }
        let k = self.bars.partition_point(|b| b.time <= t) - 1;
        k as f64 + (t - self.bars[k].time) as f64 / (self.bars[k + 1].time - self.bars[k].time).max(1) as f64
    }
    fn i2t(&self, i: f64) -> i64 {
        let n = self.bars.len();
        if n == 0 { return 0; }
        let (f, l) = (self.bars[0].time, self.bars[n - 1].time);
        if i <= 0.0 { return f + (i * self.iv as f64).round() as i64; }
        if i >= (n - 1) as f64 { return l + ((i - (n - 1) as f64) * self.iv as f64).round() as i64; }
        let k = i.floor() as usize;
        self.bars[k].time + ((self.bars[k + 1].time - self.bars[k].time) as f64 * (i - k as f64)).round() as i64
    }
    fn to_screen(&self, p: (i64, f64)) -> (f64, f64) {
        let (plot, ph) = self.geom;
        (plot - (self.right - self.t2i(p.0) - 0.5) * self.bw, self.scale().at(p.1) * ph)
    }
    /// A place on the screen as (time, price): on the centre of a bar, and the price at its open, high, low or close if one is close
    fn from_screen(&self, (x, y): (f64, f64), magnet: bool) -> (i64, f64) {
        let (plot, ph) = self.geom;
        let i = (self.right - (plot - x) / self.bw - 0.5).round();
        let sc = self.scale();
        let mut price = sc.price(y / ph);
        if let Some(b) = self.bars.get(i.max(0.0) as usize).filter(|_| magnet && i >= 0.0) {
            let near = [b.open, b.high, b.low, b.close].into_iter().map(|v| ((sc.at(v) * ph - y).abs(), v)).min_by(|a, b| a.0.total_cmp(&b.0));
            if let Some((d, v)) = near { if d < 14.0 { price = v; } }
        }
        (self.i2t(i), price)
    }
    fn screen_pts(&self, d: &Drawing) -> Vec<(f64, f64)> { d.pts.iter().map(|p| self.to_screen(*p)).collect() }
    fn calc_inds(&mut self) {
        let mut errs = vec![];
        self.inds = self.specs.iter().filter_map(|s| match s.strip_prefix("s:") {
            Some(id) => {
                let (code, params) = self.scripts.get(id)?;
                match script::run(code, &self.bars, params) {
                    Ok(r) => Some(r.ind),
                    Err(e) => { errs.push(e); None }
                }
            }
            None if s == "cvdd" => Some(match (btc_usd(&self.symbol), self.chain.cvdd.is_empty()) {
                (false, _) => ind::empty("solo en BTC contra el dólar"),
                (_, true) => ind::empty(&self.cvdd_note),
                _ => ind::cvdd(&self.bars, &self.chain.cvdd, self.iv),
            }),
            None => ind::build(s, &self.bars),
        }).collect();
        self.errs = errs;
    }
    /// With CVDD on the chart, and once the exchange has no more: the prices of Bitcoin from
    /// before, so that its older bottoms are seen too. True if it has added any.
    fn prehistory(&mut self) -> bool {
        if !self.whole || self.bars.is_empty() || !btc_usd(&self.symbol) || !self.specs.iter().any(|s| s == "cvdd") { return false; }
        let mut b = onchain::before(&self.chain.old, self.bars[0].time, self.iv);
        if b.is_empty() { return false; }
        self.right += b.len() as f64;
        b.append(&mut self.bars);
        self.bars = b;
        self.rsi = calc::rsi_mod(&self.bars, 20, 2.0);
        self.calc_inds();
        true
    }
    /// Logarithmic prices: only in bars of a day or more. In shorter ones it would change
    /// nothing to the eye, and the heat map and the footprint need even steps.
    fn log_on(&self) -> bool { self.log && self.iv >= 86_400_000 && self.foot_mode.is_empty() }
    fn scale(&self) -> Scale { Scale { log: self.log_on(), lo: self.lo, hi: self.hi } }
    /// The lowest and highest CVDD on screen, if it is on the chart
    fn cvdd_seen(&self, first: usize, last: usize) -> Option<(f64, f64)> {
        let v = &self.inds.iter().find(|i| i.name == ind::CVDD)?.lines[0].vals;
        v.get(first..last.min(v.len()))?.iter().copied().filter(|v| v.is_finite()).fold(None, |a: Option<(f64, f64)>, v| Some(a.map_or((v, v), |(l, h)| (l.min(v), h.max(v)))))
    }
    /// bars of free room after the last one
    fn ahead(&self) -> f64 { (32.0 / self.bw).clamp(0.3, 4.0) }
    fn clamp(&mut self, plot: f64) {
        let n = self.bars.len() as f64;
        let on = plot / self.bw;
        self.right = self.right.clamp((on * 0.3).min(n), n + on * 0.6);
    }
}

impl qobject::Chart {
    fn plot(&self) -> f64 {
        (self.width() - self.rust().axis_width).max(10.0)
    }
    /// height of the price pane, and the others (0 RSI, 1 open interest, 2 delta): where they begin and end
    fn panes(&self) -> (f64, Vec<(u8, f64, f64)>) {
        let h = (self.height() - TIME_H).max(20.0);
        let r = self.rust();
        let mut on: Vec<u8> = [(0, r.rsi_on), (1, r.srv[0].on), (2, r.srv[1].on)].into_iter().filter(|p| p.1).map(|p| p.0).collect();
        on.extend(r.inds.iter().enumerate().filter(|(_, i)| !i.overlay).map(|(k, _)| 10 + k as u8));
        let each = (h * if on.len() > 3 { 0.6 / on.len() as f64 } else { [0.0, 0.24, 0.19, 0.16][on.len()] }).round();
        let ph = h - each * on.len() as f64;
        (ph, on.iter().enumerate().map(|(i, k)| (*k, ph + each * i as f64 + 8.0, ph + each * (i + 1) as f64)).collect())
    }

    fn open(mut self: Pin<&mut Self>, symbol: &QString, tf: &QString) {
        let (symbol, tf) = (symbol.to_string(), tf.to_string());
        {
            let mut r = self.as_mut().rust_mut();
            if r.symbol == symbol && r.tf == tf && !r.bars.is_empty() {
                return;
            }
            r.iv = net::tf_ms(&tf);
            if r.symbol != symbol { r.drawings = draw::load(&symbol); r.sel = None; r.grab = None; }
            r.symbol = symbol;
            r.tf = tf;
            r.bars.clear();
            r.rsi.clear();
            r.whole = false;
            r.oi.clear();
            r.heat = None;
            r.liq_note.clear();
            r.cross = None;
            r.foot = None;
            for s in &mut r.srv { s.raw.clear(); s.bars.clear(); s.note.clear(); }
        }
        self.as_mut().set_manual(false);
        self.as_mut().set_crosshair(false);
        self.as_mut().set_tool(QString::default());
        self.as_mut().set_pending(false);
        let sel = self.rust().sel.is_some();
        self.as_mut().set_selected(sel);
        self.as_mut().set_heat(0, 0, &[]);
        self.as_mut().set_error(QString::default());
        self.as_mut().set_loading(true);
        self.as_mut().start();
        self.polish();
    }

    /// The threads of this market: history and live bars, and the open interest
    fn start(mut self: Pin<&mut Self>) {
        let (gen, stop, symbol, tf) = {
            let mut r = self.as_mut().rust_mut();
            r.stop.store(true, Ordering::Relaxed);
            r.stop = Arc::new(AtomicBool::new(false));
            r.gen += 1;
            r.paging = false;
            r.heat_busy = false;
            (r.gen, r.stop.clone(), r.symbol.clone(), r.tf.clone())
        };
        let qt = self.qt_thread();
        std::thread::spawn(move || {
            let fresh = || {
                let got = net::bars(&symbol, &tf, None, 1000);
                let _ = qt.queue(move |mut c| {
                    if c.rust().gen != gen {
                        return;
                    }
                    c.as_mut().set_loading(false);
                    match got {
                        Ok(b) if b.is_empty() && c.rust().bars.is_empty() => c.as_mut().set_error(QString::from("No hay velas de este mercado")),
                        Ok(b) => {
                            c.as_mut().set_error(QString::default());
                            c.as_mut().rust_mut().merge(b);
                            c.as_mut().make_heat();
                            if c.rust().foot.is_none() { c.as_mut().start_foot(); }
                        }
                        Err(e) => {
                            eprintln!("hyperv: velas: {e}");
                            if c.rust().bars.is_empty() {
                                c.as_mut().set_error(QString::from("Sin conexión. Lo sigo intentando…"));
                            }
                        }
                    }
                    c.polish();
                });
            };
            // no more than ~10 times a second to the screen
            let mut shown = 0;
            net::live_bars(&symbol, &tf, &stop, fresh, |b| {
                let now = net::now_ms();
                if now - shown < 100 {
                    return;
                }
                shown = now;
                let _ = qt.queue(move |mut c| {
                    if c.rust().gen != gen || c.rust().bars.is_empty() {
                        return;
                    }
                    let (new_bar, wider) = {
                        let l = c.rust().bars[c.rust().bars.len() - 1];
                        (b.time > l.time, b.high > l.high || b.low < l.low)
                    };
                    // a jump of more than one bar is a hole: the next history fills it
                    c.as_mut().rust_mut().merge(vec![b]);
                    if new_bar || (wider && now - c.rust().heat_at > 3000) {
                        c.as_mut().make_heat();
                    }
                    c.polish();
                });
            });
        });
        self.as_mut().rust_mut().foot = None;
        self.as_mut().start_liq();
        self.as_mut().start_foot();
        self.as_mut().start_cvdd();
        self.start_srv();
    }

    /// Bitcoin's CVDD: what is on disk at once, and the days that are missing
    fn start_cvdd(mut self: Pin<&mut Self>) {
        let stop = {
            let mut r = self.as_mut().rust_mut();
            r.cvdd_stop.store(true, Ordering::Relaxed);
            if !r.specs.iter().any(|s| s == "cvdd") || !btc_usd(&r.symbol) { return; }
            r.cvdd_stop = Default::default();
            if r.chain.cvdd.is_empty() { r.cvdd_note = "cargando…".into(); }
            r.cvdd_stop.clone()
        };
        let qt = self.qt_thread();
        let send = move |data: onchain::Data, note: &str| {
            let note = note.to_string();
            let _ = qt.queue(move |mut c| {
                {
                    let mut r = c.as_mut().rust_mut();
                    r.cvdd_note = note;
                    if !data.cvdd.is_empty() { r.chain = data; }
                    if !r.prehistory() { r.calc_inds(); }
                }
                c.polish();
            });
        };
        std::thread::spawn(move || while !stop.load(Ordering::Relaxed) {
            let old = onchain::kept().0;
            if !old.cvdd.is_empty() { send(old, ""); }
            let mut pause = std::time::Duration::from_secs(3600);
            match onchain::news() {
                Ok(d) => send(d, ""),
                Err(e) => {
                    eprintln!("hyperv: CVDD: {e}");
                    send(Default::default(), "sin datos ahora, lo intento más tarde");
                    pause = onchain::RETRY;
                }
            }
            net::wait(&stop, pause.as_millis() as u64);
        });
    }

    fn start_foot(mut self: Pin<&mut Self>) {
        let (gen, f, stop, sym, bars) = {
            let mut r = self.as_mut().rust_mut();
            r.foot_stop.store(true, Ordering::Relaxed);
            r.foot = None;
            if r.foot_mode.is_empty() || r.bars.is_empty() { return; }
            r.foot_stop = Default::default();
            let f: foot::Shared = Arc::new(std::sync::Mutex::new(Foot::new(&r.bars, r.iv)));
            r.foot = Some(f.clone());
            let bars = r.bars[r.bars.len().saturating_sub(60)..].to_vec();
            (r.gen, f, r.foot_stop.clone(), r.symbol.clone(), bars)
        };
        let qt = self.qt_thread();
        let shown = Arc::new(std::sync::atomic::AtomicI64::new(0));
        std::thread::spawn(move || foot::run(f, sym, bars, stop, move || {
            let now = net::now_ms();
            if now - shown.swap(now, Ordering::Relaxed).min(now) < 120 { return; }
            let _ = qt.queue(move |c| if c.rust().gen == gen { c.polish() });
        }));
    }
    fn pick_tool(mut self: Pin<&mut Self>, kind: &QString) {
        let kind = kind.to_string();
        let kind = if draw::need(&kind) > 0 && kind != self.rust().tool.to_string() { kind } else { String::new() };
        // a tool left half done leaves nothing
        if self.rust().pending {
            if let Some(i) = self.rust().sel { self.as_mut().rust_mut().drawings.remove(i); }
            self.as_mut().rust_mut().sel = None;
            self.as_mut().set_pending(false);
        }
        self.as_mut().rust_mut().grab = None;
        if !kind.is_empty() { self.as_mut().rust_mut().sel = None; }
        let sel = self.rust().sel.is_some();
        self.as_mut().set_selected(sel);
        self.as_mut().set_tool(QString::from(&kind));
        self.polish();
    }
    fn press(mut self: Pin<&mut Self>, x: f64, y: f64) -> bool {
        let (plot, ph) = self.rust().geom;
        if self.rust().bars.is_empty() || x > plot || y > ph { return false; }
        let tool = self.rust().tool.to_string();
        let second = self.rust().pending;
        let took = {
            let mut r = self.as_mut().rust_mut();
            r.last_px = (x, y);
            if !tool.is_empty() {
                // the point goes above the finger, to see it
                let pt = r.from_screen((x, y - 40.0), true);
                if second {
                    if let Some(i) = r.sel { r.drawings[i].pts[1] = pt; }
                    r.grab = Some(Grab { kind: GrabKind::Create(1, true), start: (x, y), orig: vec![] });
                } else {
                    let d = Drawing { kind: tool.clone(), pts: vec![pt; draw::need(&tool)], colour: draw::COLOURS[0] };
                    r.drawings.push(d);
                    r.sel = Some(r.drawings.len() - 1);
                    let k = draw::need(&tool) - 1;
                    r.grab = Some(Grab { kind: GrabKind::Create(k, false), start: (x, y), orig: vec![] });
                }
                true
            } else if let Some(i) = r.sel {
                let sp = r.screen_pts(&r.drawings[i]);
                if let Some(k) = (0..sp.len()).filter(|k| (sp[*k].0 - x).hypot(sp[*k].1 - y) < 28.0).min_by(|a, b| (sp[*a].0 - x).hypot(sp[*a].1 - y).total_cmp(&(sp[*b].0 - x).hypot(sp[*b].1 - y))) {
                    r.grab = Some(Grab { kind: GrabKind::Point(k), start: (x, y), orig: sp });
                    true
                } else if draw::distance(&r.drawings[i].kind, &sp, (x, y), plot) < 18.0 {
                    r.grab = Some(Grab { kind: GrabKind::Body, start: (x, y), orig: sp });
                    true
                } else { false }
            } else { false }
        };
        if took { self.as_mut().set_selected(true); self.polish(); }
        took
    }
    fn drag(mut self: Pin<&mut Self>, x: f64, y: f64) {
        {
            let mut r = self.as_mut().rust_mut();
            r.last_px = (x, y);
            let (Some(i), Some(g)) = (r.sel, r.grab.as_ref()) else { return };
            let (dx, dy) = (x - g.start.0, y - g.start.1);
            let new: Vec<(i64, f64)> = match g.kind {
                GrabKind::Create(k, _) => { let pt = r.from_screen((x, y - 40.0), true); let mut p = r.drawings[i].pts.clone(); p[k] = pt; p }
                GrabKind::Point(k) => { let pt = r.from_screen((g.orig[k].0 + dx, g.orig[k].1 + dy), true); let mut p = r.drawings[i].pts.clone(); p[k] = pt; p }
                // the whole thing keeps its shape: the same shift for every point, no magnet
                GrabKind::Body => g.orig.iter().map(|o| r.from_screen((o.0 + dx, o.1 + dy), false)).collect(),
            };
            r.drawings[i].pts = new;
        }
        self.polish();
    }
    fn release(mut self: Pin<&mut Self>) {
        let Some(g) = self.as_mut().rust_mut().grab.take() else { return };
        let (start, last) = (g.start, self.rust().last_px);
        let tool = self.rust().tool.to_string();
        let near = (last.0 - start.0).hypot(last.1 - start.1) < 12.0;
        if let GrabKind::Create(_, second) = g.kind {
            if draw::need(&tool) == 2 && !second && near {
                // a tap: the second point comes with the next one
                self.as_mut().set_pending(true);
                self.polish();
                return;
            }
            self.as_mut().set_pending(false);
            self.as_mut().set_tool(QString::default());
        }
        self.as_mut().save_drawings();
        self.polish();
    }
    fn choose(mut self: Pin<&mut Self>, x: f64, y: f64) {
        let (plot, _) = self.rust().geom;
        let hit = {
            let r = self.rust();
            (0..r.drawings.len()).rev().map(|i| (i, draw::distance(&r.drawings[i].kind, &r.screen_pts(&r.drawings[i]), (x, y), plot))).filter(|(_, d)| *d < 18.0).min_by(|a, b| a.1.total_cmp(&b.1)).map(|h| h.0)
        };
        self.as_mut().rust_mut().sel = hit;
        self.as_mut().set_selected(hit.is_some());
        self.polish();
    }
    fn remove_selected(mut self: Pin<&mut Self>) {
        if let Some(i) = self.as_mut().rust_mut().sel.take() { self.as_mut().rust_mut().drawings.remove(i); }
        self.as_mut().set_selected(false);
        self.as_mut().set_pending(false);
        self.as_mut().set_tool(QString::default());
        self.as_mut().rust_mut().grab = None;
        self.as_mut().save_drawings();
        self.polish();
    }
    fn clear_drawings(mut self: Pin<&mut Self>) {
        {
            let mut r = self.as_mut().rust_mut();
            r.drawings.clear();
            r.sel = None;
            r.grab = None;
        }
        self.as_mut().set_selected(false);
        self.as_mut().set_pending(false);
        self.as_mut().set_tool(QString::default());
        self.as_mut().save_drawings();
        self.polish();
    }
    fn paint_selected(mut self: Pin<&mut Self>, colour: &QString) {
        if let (Some(c), Some(i)) = (draw::parse_hex(&colour.to_string()), self.rust().sel) {
            self.as_mut().rust_mut().drawings[i].colour = c;
            self.as_mut().save_drawings();
            self.polish();
        }
    }
    fn save_drawings(self: Pin<&mut Self>) {
        let r = self.rust();
        if !r.symbol.is_empty() { draw::save(&r.symbol, &r.drawings); }
    }
    fn set_scripts(mut self: Pin<&mut Self>, json: &QString) {
        let v: serde_json::Value = serde_json::from_str(&json.to_string()).unwrap_or_default();
        {
            let mut r = self.as_mut().rust_mut();
            r.scripts = v.as_array().into_iter().flatten().filter_map(|s| {
                let params = s["params"].as_object().map(|m| m.iter().filter_map(|(k, v)| Some((k.clone(), v.as_f64()?))).collect()).unwrap_or_default();
                Some((s["id"].as_str()?.to_string(), (s["code"].as_str()?.to_string(), params)))
            }).collect();
            r.calc_inds();
        }
        self.polish();
    }
    fn trial(&self, code: &QString, params: &QString) -> QString {
        let params: HashMap<String, f64> = serde_json::from_str::<serde_json::Value>(&params.to_string()).ok()
            .and_then(|v| v.as_object().map(|m| m.iter().filter_map(|(k, v)| Some((k.clone(), v.as_f64()?))).collect())).unwrap_or_default();
        let r = self.rust();
        let out = match script::run(&code.to_string(), &r.bars, &params) {
            Ok(x) => json!({ "error": null, "log": x.log, "inputs": x.inputs, "name": x.ind.name, "overlay": x.ind.overlay, "plots": x.ind.lines.len() }),
            Err(e) => json!({ "error": e }),
        };
        QString::from(&out.to_string())
    }
    fn examples(&self) -> QString {
        QString::from(&json!(script::EXAMPLES).to_string())
    }
    fn indicators(mut self: Pin<&mut Self>, specs: &QString) {
        let list: Vec<String> = specs.to_string().split(',').filter(|s| !s.is_empty()).map(String::from).collect();
        if list == self.rust().specs { return; }
        {
            let mut r = self.as_mut().rust_mut();
            r.specs = list;
            r.calc_inds();
        }
        self.as_mut().start_cvdd();
        self.polish();
    }
    fn footprint(mut self: Pin<&mut Self>, mode: &QString) {
        let m = mode.to_string();
        let was = std::mem::replace(&mut self.as_mut().rust_mut().foot_mode, m.clone());
        if was.is_empty() != m.is_empty() {
            let plot = self.plot();
            {
                // cells need room; without them, back to a usual width
                let mut r = self.as_mut().rust_mut();
                r.bw = if m.is_empty() { 8.0 } else { r.bw.max(76.0) };
                r.right = r.bars.len() as f64 + r.ahead();
                r.clamp(plot);
            }
            self.as_mut().start_foot();
        }
        self.polish();
    }

    /// Open interest and delta of the user's server
    fn start_srv(mut self: Pin<&mut Self>) {
        let (gen, stop, on, coin, iv) = {
            let mut r = self.as_mut().rust_mut();
            r.srv_stop.store(true, Ordering::Relaxed);
            let on = [r.srv[0].on, r.srv[1].on];
            if on == [false; 2] || r.symbol.is_empty() { return; }
            let (v, coin) = net::parse(&r.symbol);
            let note = if v == net::Venue::Hl { "cargando…" } else { "solo en Hyperliquid" };
            for s in &mut r.srv { s.note = note.into(); }
            if v != net::Venue::Hl { return; }
            r.srv_stop = Default::default();
            (r.gen, r.srv_stop.clone(), on, coin, r.iv)
        };
        let qt = self.qt_thread();
        std::thread::spawn(move || while !stop.load(Ordering::Relaxed) {
            for k in (0..2).filter(|k| on[*k]) {
                let key = (k, coin.clone());
                let mut rows = READ.lock().unwrap().get_or_insert_default().remove(&key).unwrap_or_default();
                // three days of open interest weigh 6 MB: no more than what is needed
                let now = net::now_ms();
                let from = now - (iv * 300).clamp(6 * 3_600_000, if k == 0 { 72 } else { 336 } * 3_600_000);
                let near = rows.last().filter(|l| rows[0].0 <= from + 600_000 && now - l.0 < 3_600_000).map(|l| l.0);
                let since = near.map_or(from, |t| t - 60_000);
                let got = net::served(&format!("/{}?coin={coin}&since_ms={since}", ["oi", "delta"][k]));
                let note = match got {
                    Ok(v) => {
                        let new = v.as_array().into_iter().flatten().filter_map(|r| if k == 0 {
                            Some((r["ts_ms"].as_i64()?.div_euclid(60_000) * 60_000, net::num(&r["oi"])))
                        } else { Some((r["minute_ms"].as_i64()?, net::num(&r["buy_vol"]) - net::num(&r["sell_vol"]))) });
                        let mut m: std::collections::BTreeMap<i64, f64> = if near.is_some() { rows.into_iter().collect() } else { Default::default() };
                        m.extend(new);
                        rows = m.into_iter().collect();
                        if rows.is_empty() { "el servidor no sigue esta moneda".into() } else { String::new() }
                    }
                    Err(e) if e == "sin servidor" => "pon tu servidor en Ranking".into(),
                    Err(e) if e.contains("404") || e.contains("400") => "el servidor no sigue esta moneda".into(),
                    Err(e) => { eprintln!("hyperv: servidor: {e}"); "el servidor no responde".to_string() }
                };
                READ.lock().unwrap().get_or_insert_default().insert(key, rows.clone());
                let _ = qt.queue(move |mut c| {
                    if c.rust().gen != gen { return; }
                    { let mut r = c.as_mut().rust_mut(); r.srv[k].note = note; r.srv[k].raw = rows; r.fold(); }
                    c.polish();
                });
            }
            net::wait(&stop, 30_000);
        });
    }

    fn start_liq(mut self: Pin<&mut Self>) {
        let (gen, stop, symbol, iv) = {
            let mut r = self.as_mut().rust_mut();
            r.liq_stop.store(true, Ordering::Relaxed);
            if !r.liq_on || r.symbol.is_empty() {
                return;
            }
            r.liq_stop = Arc::new(AtomicBool::new(false));
            r.liq_note = "cargando OI…".into();
            (r.gen, r.liq_stop.clone(), r.symbol.clone(), r.iv)
        };
        let qt = self.qt_thread();
        let send = move |rows: Vec<(i64, f64)>, note: Option<String>| {
            let _ = qt.queue(move |mut c| {
                if c.rust().gen != gen {
                    return;
                }
                if let Some(n) = note {
                    c.as_mut().rust_mut().liq_note = n;
                }
                if !rows.is_empty() {
                    c.as_mut().rust_mut().oi.extend(rows);
                    c.as_mut().make_heat();
                }
                c.polish();
            });
        };
        let Some(period) = net::oi_period(iv) else {
            send(vec![], Some("solo con velas de 5m a 4h".into()));
            return;
        };
        std::thread::spawn(move || {
            let mut pair = None;
            let mut done = false;
            while !stop.load(Ordering::Relaxed) {
                let mut turn = || -> net::Res<()> {
                    if pair.is_none() {
                        pair = net::oi_pair(&symbol, period)?;
                    }
                    let Some(p) = &pair else {
                        send(vec![], Some("sin perpetuo USDT en Binance".into()));
                        return Ok(());
                    };
                    if done {
                        send(net::oi_page(p, period, None)?, Some(String::new()));
                    } else {
                        // Binance keeps 30 days
                        let from = net::now_ms() - (30 * 86_400_000 - iv).min(2000 * iv);
                        net::oi_history(p, period, from, &stop, |r| send(r, Some(String::new())))?;
                        done = true;
                    }
                    send(vec![net::oi_now(p, iv)?], None);
                    Ok(())
                };
                if let Err(e) = turn() {
                    eprintln!("hyperv: OI: {e}");
                    if !done {
                        send(vec![], Some("sin datos de OI".into()));
                    }
                }
                net::wait(&stop, if done { 60_000 } else { 10_000 });
            }
        });
    }

    /// The heat map is computed apart, so the finger never waits for it
    fn make_heat(mut self: Pin<&mut Self>) {
        let (gen, bars, oi) = {
            let mut r = self.as_mut().rust_mut();
            if !r.liq_on || r.bars.is_empty() || r.oi.is_empty() {
                return;
            }
            if r.heat_busy {
                r.heat_dirty = true;
                return;
            }
            r.heat_busy = true;
            r.heat_dirty = false;
            r.heat_at = net::now_ms();
            let iv = r.iv;
            let from = r.bars.len().saturating_sub(2000);
            let bars = r.bars[from..].to_vec();
            let oi: Vec<_> = bars.iter().map(|b| r.oi.get(&(b.time + iv)).copied()).collect();
            (r.gen, bars, oi)
        };
        let qt = self.qt_thread();
        std::thread::spawn(move || {
            let h = calc::heat(&bars, &calc::liquidations(&bars, &oi), 400.0);
            let _ = qt.queue(move |mut c| {
                if c.rust().gen != gen {
                    return;
                }
                c.as_mut().rust_mut().heat_busy = false;
                if !c.rust().liq_on {
                    return;
                }
                match &h {
                    Some(h) => c.as_mut().set_heat(h.cols as i32, h.rows as i32, &h.rgba),
                    None => c.as_mut().set_heat(0, 0, &[]),
                }
                c.as_mut().rust_mut().heat = h.map(|mut h| { h.rgba = vec![]; h });
                if c.rust().heat_dirty {
                    c.as_mut().make_heat();
                }
                c.polish();
            });
        });
    }

    fn pause(mut self: Pin<&mut Self>) {
        let r = self.as_mut().rust_mut();
        r.stop.store(true, Ordering::Relaxed);
        r.liq_stop.store(true, Ordering::Relaxed);
        r.srv_stop.store(true, Ordering::Relaxed);
        r.foot_stop.store(true, Ordering::Relaxed);
        r.cvdd_stop.store(true, Ordering::Relaxed);
    }
    fn resume(self: Pin<&mut Self>) {
        if self.rust().stop.load(Ordering::Relaxed) && !self.rust().symbol.is_empty() {
            self.start();
        }
    }
    fn show(mut self: Pin<&mut Self>, volume: bool, rsi: bool, liq: bool, oi: bool, delta: bool) {
        let was = self.rust().liq_on;
        let served = [self.rust().srv[0].on, self.rust().srv[1].on] != [oi, delta];
        {
            let mut r = self.as_mut().rust_mut();
            r.vol_on = volume;
            r.rsi_on = rsi;
            r.liq_on = liq;
            r.srv[0].on = oi;
            r.srv[1].on = delta;
        }
        if served { self.as_mut().start_srv(); }
        if was != liq {
            if !liq {
                self.as_mut().set_heat(0, 0, &[]);
                self.as_mut().rust_mut().heat = None;
            }
            self.as_mut().start_liq();
            self.as_mut().make_heat();
        }
        self.polish();
    }

    /// false when it cannot go on (so a throw stops)
    fn pan(mut self: Pin<&mut Self>, dx: f64, dy: f64) -> bool {
        let (plot, h) = (self.plot(), self.panes().0);
        let manual = self.rust().manual;
        let mut r = self.as_mut().rust_mut();
        let was = r.right;
        r.right -= dx / r.bw;
        r.clamp(plot);
        let moved = r.right != was;
        if manual {
            let sc = r.scale();
            (r.lo, r.hi) = (sc.price(1.0 - dy / h), sc.price(-dy / h));
        }
        drop(r);
        self.as_mut().older();
        self.polish();
        moved
    }
    fn zoom(mut self: Pin<&mut Self>, factor: f64, x: f64) {
        let plot = self.plot();
        let mut r = self.as_mut().rust_mut();
        let bw = (r.bw * factor).clamp(0.4, 150.0);
        // the bar under the fingers stays under them
        let at = r.right - (plot - x) / r.bw;
        r.bw = bw;
        r.right = at + (plot - x) / bw;
        r.clamp(plot);
        drop(r);
        self.as_mut().older();
        self.polish();
    }
    fn zoom_price(mut self: Pin<&mut Self>, factor: f64) {
        self.as_mut().set_manual(true);
        let mut r = self.as_mut().rust_mut();
        let k = 0.5 / factor.clamp(0.2, 5.0);
        let sc = r.scale();
        let (lo, hi) = (sc.price(0.5 + k), sc.price(0.5 - k));
        let (mid, half) = ((lo + hi) / 2.0, (hi - lo) / 2.0);
        if half > mid.abs() * 1e-6 && if sc.log { lo > 1e-9 && hi < 1e12 } else { half < mid.abs() * 20.0 } {
            (r.lo, r.hi) = (lo, hi);
        }
        drop(r);
        self.polish();
    }
    fn set_log(mut self: Pin<&mut Self>, on: bool) {
        if self.rust().log == on { return; }
        self.as_mut().rust_mut().log = on;
        self.auto_price();
    }
    fn auto_price(mut self: Pin<&mut Self>) {
        self.as_mut().set_manual(false);
        self.polish();
    }
    fn go_live(mut self: Pin<&mut Self>) {
        let mut r = self.as_mut().rust_mut();
        r.right = r.bars.len() as f64 + r.ahead();
        drop(r);
        self.auto_price();
    }
    fn marks(mut self: Pin<&mut Self>, prices: &QString) {
        self.as_mut().rust_mut().marks = prices.to_string().split(',').filter_map(|p| p.parse().ok()).collect();
        self.polish();
    }
    fn cross(mut self: Pin<&mut Self>, x: f64, y: f64) {
        self.as_mut().rust_mut().cross = Some((x, y));
        self.as_mut().set_crosshair(true);
        self.polish();
    }
    fn clear_cross(mut self: Pin<&mut Self>) {
        self.as_mut().rust_mut().cross = None;
        self.as_mut().set_crosshair(false);
        self.polish();
    }
    fn tick(self: Pin<&mut Self>) {
        self.polish();
    }
    fn is_on_screen(&self) -> bool {
        self.on_screen()
    }

    /// More history when the first bars are near
    fn older(mut self: Pin<&mut Self>) {
        let plot = self.plot();
        let (gen, symbol, tf, end) = {
            let mut r = self.as_mut().rust_mut();
            if r.paging || r.whole || r.bars.is_empty() || r.bars.len() >= MAX_BARS || r.right - plot / r.bw > 150.0 {
                return;
            }
            r.paging = true;
            (r.gen, r.symbol.clone(), r.tf.clone(), r.bars[0].time - 1)
        };
        let qt = self.qt_thread();
        std::thread::spawn(move || {
            let got = net::bars(&symbol, &tf, Some(end), 1000);
            if got.is_err() {
                std::thread::sleep(std::time::Duration::from_secs(3));
            }
            let _ = qt.queue(move |mut c| {
                if c.rust().gen != gen {
                    return;
                }
                let mut r = c.as_mut().rust_mut();
                r.paging = false;
                if let Ok(mut b) = got {
                    b.retain(|b| b.time <= end);
                    r.whole = b.is_empty();
                    // glued by hand: older than what there is, with or without holes
                    let k = b.len();
                    b.append(&mut r.bars);
                    r.bars = b;
                    r.right += k as f64;
                    if !r.prehistory() {
                        r.rsi = calc::rsi_mod(&r.bars, 20, 2.0);
                        r.calc_inds();
                    }
                    r.fold();
                }
                drop(r);
                c.as_mut().make_heat();
                c.polish();
            });
        });
    }

    // ── Drawing ─────────────────────────────────────────────────────────
    fn rebuild(mut self: Pin<&mut Self>) {
        let (w, h) = (self.width(), self.height());
        if w < 20.0 || h < 40.0 {
            return;
        }
        let (plot, (ph, panes), dpr) = (self.plot(), self.panes(), self.dpr());
        let mut mesh = std::mem::take(&mut self.as_mut().rust_mut().mesh);
        let mut text = std::mem::take(&mut self.as_mut().rust_mut().text);
        mesh.clear();
        text.clear();
        let r1 = (h - TIME_H).max(20.0);
        let manual = self.rust().manual;
        let (scene, rect) = self.as_mut().rust_mut().draw(&mut Pen { v: &mut mesh, t: &mut text, dpr }, Size { w, h, plot, ph, r1, panes }, manual);
        self.as_mut().set_mesh(&mesh);
        self.as_mut().set_text(&text);
        self.as_mut().rust_mut().mesh = mesh;
        self.as_mut().rust_mut().text = text;
        let [x, y, rw, rh, sx, sy, sw, sh] = rect;
        self.as_mut().set_heat_rect(x, y, rw, rh, sx, sy, sw, sh);
        self.set_scene(QString::from(&scene));
    }
}

/// The CVDD is Bitcoin's, in dollars
fn btc_usd(symbol: &str) -> bool {
    let (base, quote) = net::split_pair(symbol);
    base == "BTC" && quote.contains("USD")
}

/// The prices of the pane, from `hi` (0, at the top) to `lo` (1)
#[derive(Clone, Copy)]
struct Scale { log: bool, lo: f64, hi: f64 }
impl Scale {
    fn at(&self, p: f64) -> f64 {
        if self.log { (self.hi / p.max(1e-9)).ln() / (self.hi / self.lo.max(1e-9)).ln() } else { (self.hi - p) / (self.hi - self.lo) }
    }
    fn price(&self, k: f64) -> f64 {
        if self.log { self.hi * (self.lo.max(1e-9) / self.hi).powf(k) } else { self.hi - k * (self.hi - self.lo) }
    }
}

struct Size { w: f64, h: f64, plot: f64, ph: f64, r1: f64, panes: Vec<(u8, f64, f64)> }

type Rgba = [u8; 4];
const fn a(c: [u8; 3], a: u16) -> Rgba {
    [(c[0] as u16 * a / 255) as u8, (c[1] as u16 * a / 255) as u8, (c[2] as u16 * a / 255) as u8, a as u8]
}
const UP: [u8; 3] = [0, 255, 183];
const DOWN: [u8; 3] = [255, 107, 107];
const GREY: [u8; 3] = [148, 160, 155];
const GRID: Rgba = a([255, 255, 255], 16);
const RSI: [u8; 3] = [33, 150, 243];

const OI: [u8; 3] = [0, 229, 255];
const POC: [u8; 3] = [255, 90, 216];
const VALUE: [u8; 3] = [91, 156, 246];

struct Pen<'a> { v: &'a mut Vec<u8>, t: &'a mut Vec<u8>, dpr: f64 }
impl Pen<'_> {
    /// Small numbers (cpp/meshitem.h): colour 0 white, 1 up, 2 down. `x`: where they begin; cut to 0..max
    fn text(&mut self, s: &str, x: f64, y: f64, colour: usize, max: f64) {
        const CHARS: &str = "0123456789,KM+-ΣV ";
        const N: f64 = 18.0;
        let (x, y) = (self.snap(x), self.snap(y - 7.0));
        for (i, c) in s.chars().enumerate() {
            let Some(k) = CHARS.chars().position(|q| q == c) else { continue };
            let x0 = x + i as f64 * 6.0;
            if x0 < 0.0 || x0 + 6.0 > max { continue; }
            let (u0, u1, v0, v1) = (k as f64 / N, (k + 1) as f64 / N, colour as f64 / 3.0, (colour + 1) as f64 / 3.0);
            for (px, py, u, v) in [(x0, y, u0, v0), (x0 + 6.0, y, u1, v0), (x0, y + 14.0, u0, v1), (x0 + 6.0, y, u1, v0), (x0 + 6.0, y + 14.0, u1, v1), (x0, y + 14.0, u0, v1)] {
                for f in [px, py, u, v] { self.t.extend_from_slice(&(f as f32).to_ne_bytes()); }
            }
        }
    }
    /// A line cut to the rectangle
    fn seg(&mut self, p: (f64, f64), q: (f64, f64), w: f64, col: Rgba, r: (f64, f64, f64, f64)) {
        if let Some((p, q)) = clip(p, q, r) { self.line(p, q, w, col); }
    }
    /// A round spot
    fn dot(&mut self, p: (f64, f64), r: f64, c: Rgba) {
        let pt = |k: usize| { let t = k as f64 / 10.0 * std::f64::consts::TAU; (p.0 + r * t.cos(), p.1 + r * t.sin()) };
        for k in 0..10 {
            for (x, y) in [p, pt(k), pt(k + 1)] { self.at(x, y, c); }
        }
    }
    fn at(&mut self, x: f64, y: f64, c: Rgba) {
        self.v.extend_from_slice(&(x as f32).to_ne_bytes());
        self.v.extend_from_slice(&(y as f32).to_ne_bytes());
        self.v.extend_from_slice(&c);
    }
    fn snap(&self, v: f64) -> f64 { (v * self.dpr).round() / self.dpr }
    fn rect(&mut self, x0: f64, y0: f64, x1: f64, y1: f64, c: Rgba) {
        if x1 <= x0 || y1 <= y0 { return; }
        for (x, y) in [(x0, y0), (x1, y0), (x0, y1), (x1, y0), (x1, y1), (x0, y1)] { self.at(x, y, c); }
    }
    /// From one colour above to another below, cut to 0..max
    fn fade(&mut self, x0: f64, x1: f64, top: (f64, Rgba), bottom: (f64, Rgba), max: f64) {
        let h = bottom.0 - top.0;
        let (y0, y1) = (top.0.max(0.0), bottom.0.min(max));
        if x1 <= x0 || y1 <= y0 { return; }
        let at = |y: f64| -> Rgba { let k = (y - top.0) / h; std::array::from_fn(|i| (top.1[i] as f64 + (bottom.1[i] as f64 - top.1[i] as f64) * k) as u8) };
        let (c0, c1) = (at(y0), at(y1));
        for (x, y, c) in [(x0, y0, c0), (x1, y0, c0), (x0, y1, c1), (x1, y0, c0), (x1, y1, c1), (x0, y1, c1)] { self.at(x, y, c); }
    }
    fn hline(&mut self, x0: f64, x1: f64, y: f64, c: Rgba) {
        let y = self.snap(y);
        self.rect(x0, y, x1, y + 1.0 / self.dpr.min(2.0), c);
    }
    fn vline(&mut self, x: f64, y0: f64, y1: f64, c: Rgba) {
        let x = self.snap(x);
        self.rect(x, y0, x + 1.0 / self.dpr.min(2.0), y1, c);
    }
    fn dashes(&mut self, x0: f64, x1: f64, y: f64, c: Rgba) {
        let mut x = x0;
        while x < x1 { self.hline(x, (x + 4.0).min(x1), y, c); x += 8.0; }
    }
    /// A line with soft edges
    fn line(&mut self, p: (f64, f64), q: (f64, f64), width: f64, c: Rgba) {
        let (dx, dy) = (q.0 - p.0, q.1 - p.1);
        let l = dx.hypot(dy);
        if l < 1e-6 { return; }
        let soft = 1.0 / self.dpr;
        let (nx, ny) = (-dy / l, dx / l);
        let (i, o) = ((width / 2.0 - soft / 2.0).max(0.0), width / 2.0 + soft / 2.0);
        for (d0, c0, d1, c1) in [(-o, [0; 4], -i, c), (-i, c, i, c), (i, c, o, [0; 4])] {
            let f = |b: (f64, f64), d: f64| (b.0 + nx * d, b.1 + ny * d);
            let (a0, a1, b0, b1) = (f(p, d0), f(p, d1), f(q, d0), f(q, d1));
            for (v, c) in [(a0, c0), (b0, c0), (a1, c1), (b0, c0), (b1, c1), (a1, c1)] { self.at(v.0, v.1, c); }
        }
    }
}

fn hex(c: [u8; 3]) -> String { format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2]) }

/// The part of the segment p-q inside the rectangle (x0, y0, x1, y1), if any (Liang-Barsky)
fn clip(p: (f64, f64), q: (f64, f64), r: (f64, f64, f64, f64)) -> Option<((f64, f64), (f64, f64))> {
    let (dx, dy) = (q.0 - p.0, q.1 - p.1);
    let (mut t0, mut t1) = (0.0f64, 1.0f64);
    for (d, d0) in [(-dx, p.0 - r.0), (dx, r.2 - p.0), (-dy, p.1 - r.1), (dy, r.3 - p.1)] {
        if d == 0.0 {
            if d0 < 0.0 { return None; }
        } else {
            let t = d0 / d;
            if d < 0.0 { if t > t1 { return None; } t0 = t0.max(t); } else { if t < t0 { return None; } t1 = t1.min(t); }
        }
    }
    Some(((p.0 + dx * t0, p.1 + dy * t0), (p.0 + dx * t1, p.1 + dy * t1)))
}

/// A series as a line over the bars `range`, cut to `rect`
#[allow(clippy::too_many_arguments)]
fn trace(pen: &mut Pen, vals: &[f64], range: (usize, usize), x: &impl Fn(f64) -> f64, y: &impl Fn(f64) -> f64, rect: (f64, f64, f64, f64), width: f64, col: [u8; 3]) {
    for i in range.0.max(1)..range.1.min(vals.len()) {
        let (v, w) = (vals[i - 1], vals[i]);
        let (v, w) = (y(v), y(w));
        if !v.is_finite() || !w.is_finite() { continue; }
        if let Some((p, q)) = clip((x(i as f64 - 1.0), v), (x(i as f64), w), rect) { pen.line(p, q, width, a(col, 255)); }
    }
}

/// 1, 2, 2.5 or 5 by a power of ten, at least `min`
fn nice(min: f64) -> f64 {
    let p = 10f64.powf(min.log10().floor());
    [1.0, 2.0, 2.5, 5.0, 10.0].iter().map(|k| k * p).find(|s| *s >= min * 0.999).unwrap_or(10.0 * p)
}

impl ChartRust {
    fn draw(&mut self, pen: &mut Pen, s: Size, manual: bool) -> (String, [f64; 8]) {
        let mut rect = [0.0; 8];
        let n = self.bars.len();
        if n == 0 {
            return ("{}".into(), rect);
        }
        self.clamp(s.plot);
        let (bw, right, plot) = (self.bw, self.right, s.plot);
        // bar i is centred on x(i)
        let x = |i: f64| plot - (right - i - 0.5) * bw;
        let first = ((right - plot / bw).floor().max(0.0) as usize).min(n - 1);
        let last = (right.ceil().max(1.0) as usize).min(n);
        let seen = &self.bars[first..last.max(first + 1)];

        if !manual {
            let mut hi = seen.iter().map(|b| b.high).fold(f64::MIN, f64::max);
            let mut lo = seen.iter().map(|b| b.low).fold(f64::MAX, f64::min);
            // the scale takes in the CVDD while the bars keep `BARS_KEEP` of the height;
            // with less, it stays out and the legend says so
            let log = self.log_on();
            let size = |lo: f64, hi: f64| if log { (hi / lo.max(1e-9)).ln() } else { hi - lo };
            if let Some((l, h)) = self.cvdd_seen(first, last) {
                let (l, h) = (lo.min(l), hi.max(h));
                if size(lo, hi) >= size(l, h) * BARS_KEEP { (lo, hi) = (l, h); }
            }
            let hi = hi.max(lo + hi.abs() * 1e-5);
            let sc = Scale { log, lo, hi };
            (self.lo, self.hi) = (sc.price(1.0 + if self.vol_on { 0.22 } else { 0.08 }), sc.price(-0.10));
        }
        let (lo, hi, ph, sc) = (self.lo, self.hi, s.ph, self.scale());
        self.geom = (plot, ph);
        let y = |p: f64| sc.at(p) * ph;
        let price_at = |py: f64| sc.price(py / ph);

        // the heat map, clipped to the price pane
        if let Some(h) = &self.heat {
            let from = self.bars.partition_point(|b| b.time < h.t0) as f64;
            let (x0, x1) = (x(from) - bw / 2.0, x(from + h.cols as f64) - bw / 2.0);
            let (y0, y1) = (y((h.low + h.rows as i64) as f64 * h.step), y(h.low as f64 * h.step));
            let (cx0, cx1, cy0, cy1) = (x0.max(0.0), x1.min(plot), y0.max(0.0), y1.min(ph));
            if cx1 > cx0 && cy1 > cy0 {
                let (kx, ky) = (h.cols as f64 / (x1 - x0), h.rows as f64 / (y1 - y0));
                rect = [cx0, cy0, cx1 - cx0, cy1 - cy0, (cx0 - x0) * kx, (cy0 - y0) * ky, (cx1 - cx0) * kx, (cy1 - cy0) * ky];
            }
            // what is still alive goes on to the right, with its amount as a bar at the edge
            let mid = |r: usize| y(((h.low + r as i64) as f64 + 0.5) * h.step);
            for (r, w) in h.last.windows(2).enumerate().filter(|(_, w)| w[0].1 > 0.0 || w[1].1 > 0.0) {
                let c = |t: f32| calc::premul(calc::palette(t), 0.9);
                pen.fade(x1.max(0.0), plot, (mid(r + 1), c(w[1].1)), (mid(r), c(w[0].1)), ph);
            }
            for (r, (_, t)) in h.last.iter().enumerate().filter(|(_, v)| v.1 > 0.0) {
                let low = (h.low + r as i64) as f64 * h.step;
                let (a, b) = (y(low + h.step).max(0.0), y(low).min(ph));
                let mut c = calc::palette(*t);
                c[3] = 0.35 + 0.5 * t;
                pen.rect(plot - plot * 0.1 * *t as f64, a, plot, b, calc::premul(c, 0.8));
            }
        }

        // axes
        // the step that leaves 62 px at a price: the same all the way, or growing with the logarithm
        let step_at = |p: f64| nice(if sc.log { p * ((hi / lo).ln() / ph * 62.0).exp_m1() } else { (hi - lo) / ph * 62.0 });
        let dec_of = |step: f64| (-step.log10().floor()).max(0.0) as usize + usize::from(step < 10.0 && (step / 10f64.powf(step.log10().floor()) - 2.5).abs() < 1e-6);
        let mut prices = vec![];
        let (mut step, mut p) = (step_at(lo), 0.0);
        p += (lo / step).ceil() * step;
        while p < hi {
            let py = y(p);
            pen.hline(0.0, plot, py, GRID);
            if py > 8.0 && py < ph - 8.0 {
                prices.push(json!([py, fmt::number(p, dec_of(step))]));
            }
            step = step_at(p);
            p = ((p / step + 1e-9).floor() + 1.0) * step;
        }
        const STEPS: [i64; 16] = [1, 5, 10, 15, 30, 60, 120, 180, 360, 720, 1440, 2880, 7200, 20160, 43200, 129600];
        let gap = STEPS.iter().map(|m| m * 60_000).find(|m| *m as f64 / self.iv as f64 * bw >= 84.0).unwrap_or(525_600 * 60_000);
        let zone = fmt::local(self.bars[n - 1].time).offset().local_minus_utc() as i64 * 1000;
        // further out than that: the years, every one, two, five... with room for their four digits
        let years = (gap > 129_600 * 60_000).then(|| [1i64, 2, 5, 10].into_iter().find(|k| (k * 525_600 * 60_000) as f64 / self.iv as f64 * bw >= 46.0).unwrap_or(20));
        let slot = |t: i64| years.map_or_else(|| (t + zone).div_euclid(gap), |k| fmt::year(t).div_euclid(k));
        let mut times = vec![];
        for i in first..last {
            if i > 0 && slot(self.bars[i].time) != slot(self.bars[i - 1].time) {
                let px = x(i as f64);
                if px > 0.0 && px < plot {
                    pen.vline(px, 0.0, s.r1, GRID);
                    if px > 22.0 && px < plot - 10.0 {
                        times.push(json!([px, if years.is_some() { fmt::year(self.bars[i].time).to_string() } else { fmt::axis_time(self.bars[i].time, self.iv.max(if gap >= 86_400_000 { 86_400_000 } else { 0 })) }]));
                    }
                }
            }
        }

        // volume and candles
        let px1 = 1.0 / pen.dpr;
        let body = if bw < 2.5 { 0.0 } else { (pen.snap(bw * 0.72) - px1).max(px1) };
        let wick = (if bw > 14.0 { 1.5f64 } else { 1.0 }).max(px1);
        let top_vol = seen.iter().map(|b| b.vol).fold(0.0, f64::max);
        let foot = if self.foot_mode.is_empty() { None } else { self.foot.clone() };
        let foot = foot.as_ref().map(|f| f.lock().unwrap());
        let mult = foot.as_ref().map_or(1, |f| f.mult());
        for (k, b) in seen.iter().enumerate() {
            if let Some((f, r)) = foot.as_ref().filter(|_| bw >= 14.0).and_then(|f| f.recs.get(&b.time).map(|r| (f, r))) {
                cells(pen, f, r, b, mult, &self.foot_mode, x((first + k) as f64), bw, &y, (plot, ph));
                continue;
            }
            let c = if b.close >= b.open { UP } else { DOWN };
            let mid = pen.snap(x((first + k) as f64) - wick / 2.0) + wick / 2.0;
            let half = (body / 2.0).max(wick / 2.0);
            // cut at the edge of the axis
            let (x0, x1) = ((mid - half).max(0.0), (mid + half).min(plot));
            if x1 <= x0 { continue; }
            if self.vol_on && top_vol > 0.0 {
                pen.rect(x0, ph - (b.vol / top_vol * ph * 0.15).max(px1), x1, ph, a(c, 70));
            }
            let cut = |v: f64| v.clamp(0.0, ph);
            pen.rect((mid - wick / 2.0).max(0.0), cut(y(b.high)), (mid + wick / 2.0).min(plot), cut(y(b.low)), a(c, 255));
            if body > 0.0 {
                let (t, u) = (pen.snap(y(b.open.max(b.close))), pen.snap(y(b.open.min(b.close))));
                pen.rect(x0, cut(t), x1, cut(u.max(t + px1)), a(c, 255));
            }
        }

        // indicators over the price: Bollinger and so on
        let range = (first, (last + 1).min(n));
        for ind in self.inds.iter().filter(|i| i.overlay) {
            if let Some((la, lb, c)) = ind.fill {
                let (va, vb) = (&ind.lines[la].vals, &ind.lines[lb].vals);
                for i in range.0.max(1)..range.1.min(va.len()).min(vb.len()) {
                    let (a0, a1, b0, b1) = (va[i - 1], va[i], vb[i - 1], vb[i]);
                    let (xa, xb) = (x(i as f64 - 1.0), x(i as f64));
                    if ![a0, a1, b0, b1].iter().all(|v| v.is_finite()) || xb <= 0.0 || xa >= plot { continue; }
                    let (x0, x1) = (xa.max(0.0), xb.min(plot));
                    let at = |u: f64, v: f64, xx: f64| y(u + (v - u) * (xx - xa) / (xb - xa)).clamp(0.0, ph);
                    let col = a(c, 28);
                    let (ya0, ya1, yb0, yb1) = (at(a0, a1, x0), at(a0, a1, x1), at(b0, b1, x0), at(b0, b1, x1));
                    for (px, py) in [(x0, ya0), (x1, ya1), (x0, yb0), (x1, ya1), (x1, yb1), (x0, yb0)] { pen.at(px, py, col); }
                }
            }
            // a logarithm has no zero nor less (the lower band, at times): the line stops there
            let y = |p: f64| if sc.log && p <= 0.0 { f64::NAN } else { y(p) };
            for l in &ind.lines { trace(pen, &l.vals, range, &x, &y, (0.0, 0.0, plot, ph), 1.4, l.colour); }
        }

        // what the user drew
        let (mut dtexts, mut dlabels) = (vec![], vec![]);
        let clipr = (0.0, 0.0, plot, ph);
        for (k, d) in self.drawings.iter().enumerate() {
            let on = self.sel == Some(k);
            let (c, w) = (d.colour, if on { 2.6 } else { 1.8 });
            let sp = self.screen_pts(d);
            let far = |p: (f64, f64), q: (f64, f64), k: f64| { let l = (q.0 - p.0).hypot(q.1 - p.1).max(1e-9); (p.0 + (q.0 - p.0) / l * k, p.1 + (q.1 - p.1) / l * k) };
            match (d.kind.as_str(), sp.as_slice()) {
                ("trend", [p, q]) => pen.seg(*p, *q, w, a(c, 255), clipr),
                ("ray", [p, q]) if p != q => pen.seg(*p, far(*p, *q, 1e5), w, a(c, 255), clipr),
                ("line", [p, q]) if p != q => pen.seg(far(*p, *q, -1e5), far(*p, *q, 1e5), w, a(c, 255), clipr),
                ("hline", [p]) => {
                    pen.seg((0.0, p.1), (plot, p.1), w, a(c, 255), clipr);
                    if p.1 > 0.0 && p.1 < ph { dlabels.push(json!([p.1, fmt::price(d.pts[0].1), hex(c)])); }
                }
                ("vline", [p]) => pen.seg((p.0, 0.0), (p.0, s.r1), w, a(c, 255), (0.0, 0.0, plot, s.r1)),
                ("rect", [p, q]) => {
                    let (x0, x1, y0, y1) = (p.0.min(q.0).clamp(0.0, plot), p.0.max(q.0).clamp(0.0, plot), p.1.min(q.1).clamp(0.0, ph), p.1.max(q.1).clamp(0.0, ph));
                    pen.rect(x0, y0, x1, y1, a(c, 38));
                    for (u, v) in [((p.0, p.1), (q.0, p.1)), ((q.0, p.1), (q.0, q.1)), ((q.0, q.1), (p.0, q.1)), ((p.0, q.1), (p.0, p.1))] { pen.seg(u, v, w, a(c, 255), clipr); }
                }
                ("fib", [p, q]) => {
                    let x0 = p.0.min(q.0);
                    let levels: Vec<f64> = draw::FIB.iter().map(|f| d.pts[1].1 + (d.pts[0].1 - d.pts[1].1) * f).collect();
                    for (j, f) in draw::FIB.iter().enumerate() {
                        let yy = y(levels[j]);
                        if j > 0 {
                            let up = y(levels[j - 1]);
                            pen.rect(x0.clamp(0.0, plot), up.min(yy).clamp(0.0, ph), plot, up.max(yy).clamp(0.0, ph), a(c, if j % 2 == 1 { 22 } else { 8 }));
                        }
                        pen.seg((x0, yy), (plot, yy), if on { 1.8 } else { 1.2 }, a(c, 220), clipr);
                        if yy > 8.0 && yy < ph && x0 < plot - 40.0 { dtexts.push(json!([x0.max(0.0) + 4.0, yy - 14.0, format!("{} ({})", fmt::number(*f, 3).trim_end_matches('0').trim_end_matches(|c| c == '.' || c == ','), fmt::price(levels[j])), hex(c)])); }
                    }
                    pen.seg(*p, *q, 1.0, a(c, 140), clipr);
                }
                _ => {}
            }
            if on {
                for h in &sp { pen.dot(*h, 9.0, a([255, 255, 255], 255)); pen.dot(*h, 6.5, a(c, 255)); }
            }
        }

        // the panes below: RSI Modificado (0 to 100, more if it goes past them), open interest, delta
        let mut scales = vec![];
        for &(kind, r0, r1) in &s.panes {
            pen.rect(0.0, r0 - 8.0, s.w, r0 - 7.0, a([255, 255, 255], 30));
            if kind >= 10 {
                let ind = &self.inds[kind as usize - 10];
                let seen: Vec<f64> = ind.lines.iter().flat_map(|l| l.vals[first.min(l.vals.len())..last.min(l.vals.len())].iter().copied()).chain(ind.levels.iter().map(|l| l.0)).chain(ind.lines.iter().filter(|l| l.hist).map(|_| 0.0)).filter(|v| v.is_finite()).collect();
                let (mut top, mut bot) = ind.fixed.map_or_else(|| seen.iter().fold((f64::MIN, f64::MAX), |(t, b), v| (t.max(*v), b.min(*v))), |(b, t)| (t, b));
                if top < bot { scales.push((r0, r1, 0.0, 0.0)); continue; }
                if ind.fixed.is_none() { let m = ((top - bot) * 0.1).max(top.abs() * 1e-6).max(1e-9); (top, bot) = (top + m, bot - m); }
                if top - bot < 1e-12 { top = bot + 1e-9; }
                scales.push((r0, r1, top, bot));
                let ry = |q: f64| r0 + (top - q) / (top - bot) * (r1 - r0);
                if ind.fixed.is_some() && ind.levels.len() >= 2 {
                    pen.rect(0.0, ry(ind.levels[0].0), plot, ry(ind.levels[ind.levels.len() - 1].0), a(ind.lines[0].colour, 18));
                }
                for (q, c) in &ind.levels { pen.dashes(0.0, plot, ry(*q), a(*c, 120)); prices.push(json!([ry(*q), fmt::number(*q, 0)])); }
                if ind.fixed.is_none() { for q in [top - (top - bot) * 0.15, bot + (top - bot) * 0.15] { prices.push(json!([ry(q), fmt::compact(q)])); } }
                for l in ind.lines.iter().filter(|l| l.hist) {
                    let half = (body / 2.0).max(px1 / 2.0);
                    for i in first..last.min(l.vals.len()) {
                        let v = l.vals[i];
                        if !v.is_finite() { continue; }
                        pen.rect((x(i as f64) - half).max(0.0), ry(v.max(0.0)).max(r0), (x(i as f64) + half).min(plot), ry(v.min(0.0)).min(r1), a(l.colour, if v >= 0.0 { 210 } else { 120 }));
                    }
                }
                for l in ind.lines.iter().filter(|l| !l.hist) { trace(pen, &l.vals, range, &x, &ry, (0.0, r0, plot, r1), 1.6, l.colour); }
                continue;
            }
            let value = |i: usize| match kind { 0 => self.rsi.get(i).copied().filter(|v| v.is_finite()), k => self.srv[k as usize - 1].bars.get(&self.bars[i].time).copied() };
            let v: Vec<f64> = (first..last.max(first + 1)).filter_map(value).collect();
            let (mut top, mut bot) = v.iter().fold((f64::MIN, f64::MAX), |(t, b), v| (t.max(*v), b.min(*v)));
            match kind {
                0 => (top, bot) = (top.max(100.0), bot.min(0.0)),
                2 => { let m = top.abs().max(bot.abs()); (top, bot) = (top.max(m * 0.05), bot.min(-m * 0.05)); }
                _ => { let m = ((top - bot) * 0.12).max(top.abs() * 1e-5); (top, bot) = (top + m, bot - m); }
            }
            if kind != 0 && v.is_empty() { scales.push((r0, r1, 0.0, 0.0)); continue; }
            scales.push((r0, r1, top, bot));
            let ry = |q: f64| r0 + (top - q) / (top - bot) * (r1 - r0);
            if kind == 0 {
                pen.dashes(0.0, plot, ry(70.0), a(DOWN, 130));
                pen.dashes(0.0, plot, ry(50.0), a(GREY, 90));
                pen.dashes(0.0, plot, ry(30.0), a([76, 175, 80], 160));
                for q in [70.0, 50.0, 30.0] { prices.push(json!([ry(q), format!("{q}")])); }
            } else {
                for q in [top - (top - bot) * 0.15, bot + (top - bot) * 0.15] { prices.push(json!([ry(q), fmt::compact(q)])); }
            }
            if kind == 2 {
                pen.hline(0.0, plot, ry(0.0), a(GREY, 90));
                for i in first..last {
                    let Some(v) = value(i) else { continue };
                    let half = (body / 2.0).max(px1 / 2.0);
                    pen.rect((x(i as f64) - half).max(0.0), ry(v.max(0.0)), (x(i as f64) + half).min(plot), ry(v.min(0.0)), a(if v >= 0.0 { UP } else { DOWN }, 200));
                }
                continue;
            }
            for i in first.max(1)..(last + 1).min(n) {
                let (Some(p), Some(q)) = (value(i - 1), value(i)) else { continue };
                let (mut p, mut q) = ((x(i as f64 - 1.0), ry(p)), (x(i as f64), ry(q)));
                if p.0 >= plot || q.0 <= 0.0 { continue; }
                let m = (q.1 - p.1) / (q.0 - p.0);
                if q.0 > plot { q = (plot, p.1 + m * (plot - p.0)); }
                if p.0 < 0.0 { p = (0.0, p.1 - m * p.0); }
                pen.line(p, q, 1.8, a(if kind == 0 { RSI } else { OI }, 255));
            }
        }

        // the price now
        let now = self.bars[n - 1];
        let up = now.close >= now.open;
        let ly = y(now.close);
        if ly > 0.0 && ly < ph { pen.dashes(0.0, plot, ly, a(if up { UP } else { DOWN }, 170)); }
        let left = ((now.time + self.iv - net::now_ms()) / 1000).max(0);
        let count = if left >= 86400 { format!("{}d {}h", left / 86400, left / 3600 % 24) } else if left >= 3600 { format!("{}:{:02}:{:02}", left / 3600, left / 60 % 60, left % 60) } else { format!("{:02}:{:02}", left / 60, left % 60) };

        let marks: Vec<f64> = self.marks.iter().map(|p| y(*p)).filter(|y| *y > 0.0 && *y < ph).collect();
        for m in &marks { pen.dashes(0.0, plot, *m, [255, 209, 102, 200]); }

        // crosshair: on the bar, the price free
        let mut shown = n - 1;
        let mut cross = json!(null);
        let dec = dec_of(step_at(self.cross.map_or(now.close, |c| price_at(c.1.clamp(0.0, ph)))));
        let mut liq = None;
        if let Some((cx, cy)) = self.cross {
            shown = ((right - (plot - cx.clamp(0.0, plot)) / bw).floor().max(0.0) as usize).min(n - 1);
            let (vx, cy) = (x(shown as f64).clamp(0.0, plot), cy.clamp(0.0, s.r1));
            pen.vline(vx, 0.0, s.r1, a(GREY, 200));
            pen.hline(0.0, plot, cy, a(GREY, 200));
            let label = if cy <= ph { let p = price_at(cy); fmt::number(p, dec.max(fmt::decimals(p).min(dec + 1))) } else {
                s.panes.iter().zip(&scales).find(|(p, _)| cy <= p.2).map_or(String::new(), |(p, (r0, r1, t, b))| { let v = t - (cy - r0) / (r1 - r0) * (t - b); if p.0 == 0 || p.0 >= 10 { fmt::number(v, 1) } else { fmt::compact(v) } })
            };
            cross = json!({ "x": vx, "y": cy, "raw": if cy <= ph { json!(round_to(price_at(cy), dec)) } else { json!(null) }, "price": label, "time": fmt::full_time(self.bars[shown].time, self.iv) });
            if let (Some(h), true) = (&self.heat, cy <= ph) {
                let from = self.bars.partition_point(|b| b.time < h.t0);
                // what lies under the finger's line: three strips
                let r = (price_at(cy) / h.step).floor() as i64 - h.low;
                if shown >= from && shown - from < h.cols {
                    liq = Some((-1..=1).filter_map(|d| usize::try_from(r + d).ok()).filter(|r| *r < h.rows).map(|r| h.cells[(shown - from) * h.rows + r] as f64).sum::<f64>());
                }
            }
        }
        // the cell under the crosshair, or how the footprint is
        let foot_text = foot.as_ref().map(|f| {
            let at = self.cross.filter(|c| c.1 <= ph).and_then(|c| {
                let v = foot::view(f.recs.get(&self.bars[shown].time)?, mult, 0.7, 3.0)?;
                let k = (price_at(c.1) / (f.base * mult as f64)).floor() as i64;
                let l = v.levels.iter().find(|l| l.k == k)?;
                Some(format!("venta {} · compra {} · delta {}{}", foot::cell(l.s), foot::cell(l.b), if l.b >= l.s { "+" } else { "−" }, foot::cell((l.b - l.s).abs())))
            });
            at.unwrap_or_else(|| f.info.clone())
        });
        let b = self.bars[shown];
        let chg = (b.close / b.open - 1.0) * 100.0;
        let panes: Vec<_> = s.panes.iter().map(|&(k, r0, _)| {
            let (name, colour, text) = match k {
                k if k >= 10 => {
                    let ind = &self.inds[k as usize - 10];
                    let at = |l: &ind::Line| l.vals.get(shown).copied().filter(|v| v.is_finite()).map(|v| fmt::number(v, 2));
                    let text = if ind.lines.len() == 1 { ind.lines[0].vals.get(shown).copied().filter(|v| v.is_finite()).map_or(String::new(), |v| fmt::number(v, 2)) }
                        else { ind.lines.iter().filter_map(|l| at(l).map(|v| format!("{} {v}", l.name))).collect::<Vec<_>>().join("  ") };
                    (ind.name.as_str(), hex(ind.lines[0].colour), text)
                }
                0 => ("RSI Modificado", "#5bb3f8".into(), if self.rsi[shown].is_finite() { fmt::number(self.rsi[shown], 1) } else { String::new() }),
                k => {
                    let q = &self.srv[k as usize - 1];
                    let v = q.bars.get(&self.bars[shown].time).map_or(String::new(), |v| if k == 1 { fmt::compact(*v) } else { format!("{}{} $", if *v > 0.0 { "+" } else { "" }, fmt::compact(*v)) });
                    (if k == 1 { "Open interest" } else { "Delta agresivo" }, (if k == 1 { "#00e5ff" } else { "#00ffb7" }).into(), if q.note.is_empty() { v } else { q.note.clone() })
                }
            };
            json!([r0 - 4.0, format!("{name} {text}"), colour])
        }).collect();
        let over: Vec<_> = self.inds.iter().filter(|i| i.overlay).map(|i| {
            let v: Vec<String> = i.lines.iter().filter_map(|l| l.vals.get(shown).copied().filter(|v| v.is_finite()).map(|v| fmt::price(v))).collect();
            let c = i.lines[0].vals.get(shown).copied().filter(|v| i.name == ind::CVDD && v.is_finite());
            let out = c.map_or("", |v| if v < lo { "  ↓ más abajo" } else if v > hi { "  ↑ más arriba" } else { "" });
            json!([format!("{}  {}{}", i.name, v.join("  "), out), hex(i.lines[0].colour)])
        }).collect();
        let scene = json!({
            "errs": self.errs, "over": over, "dtexts": dtexts, "dlabels": dlabels, "prices": prices, "times": times, "ph": ph, "panes": panes, "foot": foot_text, "timeTop": s.h - TIME_H,
            "last": { "y": ly.clamp(9.0, ph - 9.0), "price": fmt::price(now.close), "count": count, "up": up },
            "cross": cross, "marks": marks,
            "bar": { "o": fmt::price(b.open), "h": fmt::price(b.high), "l": fmt::price(b.low), "c": fmt::price(b.close), "v": fmt::compact(b.vol),
                "chg": format!("{}{} %", if chg > 0.0 { "+" } else { "" }, fmt::number(chg, 2)), "up": b.close >= b.open },
            "liq": if self.liq_on { json!(if !self.liq_note.is_empty() { self.liq_note.clone() } else { liq.map_or(String::new(), |v| if v >= 1.0 { format!("≈ $ {}", fmt::compact(v)) } else { "—".into() }) }) } else { json!(null) },
            "away": right < n as f64 - 0.5,
        });
        (scene.to_string(), rect)
    }
}

/// A bar as its footprint: sold | bought at each price
#[allow(clippy::too_many_arguments)]
fn cells(pen: &mut Pen, f: &Foot, r: &foot::Rec, b: &Bar, mult: i64, mode: &str, x: f64, bw: f64, y: &impl Fn(f64) -> f64, (plot, ph): (f64, f64)) {
    let Some(v) = foot::view(r, mult, 0.7, 3.0) else { return };
    let (step, half) = (f.base * mult as f64, (bw * 0.44).min(80.0));
    let dim = if f.partial(b.time) { 0.45 } else { 1.0 };
    let al = |v: f64| (v * dim * 255.0) as u16;
    let mut rect = |x0: f64, y0: f64, x1: f64, y1: f64, c: [u8; 3], k: f64| pen.rect(x0.max(0.0), y0.max(0.0), x1.min(plot), y1.min(ph), a(c, al(k)));
    let col = if b.close >= b.open { UP } else { DOWN };
    let (yo, yc) = (y(b.open), y(b.close));
    rect(x - half - 4.0, y(b.high), x - half - 3.0, y(b.low), col, 1.0);
    rect(x - half - 5.5, yo.min(yc), x - half - 1.5, yo.max(yc).max(yo.min(yc) + 1.0), col, 1.0);
    let mut low = y(b.low);
    for l in &v.levels {
        let (t, u) = (y((l.k + 1) as f64 * step), y(l.k as f64 * step));
        low = low.max(u);
        let (t, u) = (t + 0.5, (u - 0.5).max(t + 1.5));
        match mode {
            "delta" => rect(x - half, t, x + half, u, if l.b >= l.s { UP } else { DOWN }, 0.08 + 0.62 * (l.b - l.s).abs() / v.max_d.max(1e-12)),
            "volume" => {
                let w = half * 2.0 * (l.s + l.b) / v.max_vol.max(1e-12);
                let ws = w * l.s / (l.s + l.b).max(1e-12);
                rect(x - half, t, x + half, u, [228, 232, 230], 0.05);
                rect(x - half, t, x - half + ws, u, DOWN, 0.55);
                rect(x - half + ws, t, x - half + w, u, UP, 0.55);
            }
            _ => {
                rect(x - half, t, x - 0.5, u, DOWN, 0.08 + 0.55 * l.s / v.max.max(1e-12));
                rect(x + 0.5, t, x + half, u, UP, 0.08 + 0.55 * l.b / v.max.max(1e-12));
            }
        }
        if l.k == v.poc {
            for (x0, y0, x1, y1) in [(x - half, t, x + half, t + 1.2), (x - half, u - 1.2, x + half, u), (x - half, t, x - half + 1.2, u), (x + half - 1.2, t, x + half, u)] { rect(x0, y0, x1, y1, POC, 1.0); }
        }
    }
    rect(x + half + 1.5, y((v.vah + 1) as f64 * step) + 0.5, x + half + 3.5, y(v.val as f64 * step) - 0.5, VALUE, 0.85);
    if mode == "bidask" {
        for (list, c, x0) in [(&v.buy, UP, x + half - 3.0), (&v.sell, DOWN, x - half)] {
            for (k0, k1) in foot::stacks(list, 3) { rect(x0, y((k1 + 1) as f64 * step) + 1.0, x0 + 3.0, y(k0 as f64 * step) - 1.0, c, 1.0); }
        }
    }
    let room = y(0.0) - y(step);
    let mut write = |s: &str, x: f64, at: f64, c: usize| if at > 7.0 && at < ph - 7.0 { pen.text(s, x, at, c, plot) };
    if room >= 11.0 && half >= 25.0 {
        for l in &v.levels {
            let at = y((l.k as f64 + 0.5) * step);
            if mode == "bidask" {
                let (s, q) = (foot::cell(l.s), foot::cell(l.b));
                write(&s, x - 3.0 - 6.0 * s.len() as f64, at, if v.sell.contains(&l.k) { 2 } else { 0 });
                write(&q, x + 3.0, at, usize::from(v.buy.contains(&l.k)));
            } else {
                let d = l.b - l.s;
                let s = if mode == "delta" { format!("{}{}", if d > 0.0 { "+" } else if d < 0.0 { "-" } else { "" }, foot::cell(d.abs())) } else { foot::cell(l.s + l.b) };
                write(&s, x - 3.0 * s.len() as f64, at, 0);
            }
        }
    }
    if bw >= 40.0 {
        let s = format!("{}{}", if r.d >= 0.0 { "+" } else { "-" }, foot::cell(r.d.abs()));
        write(&s, x - 3.0 * s.len() as f64, low + 10.0, if r.d >= 0.0 { 1 } else { 2 });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn b(i: i64) -> Bar { Bar { time: i * 60_000, open: 1., high: 2., low: 0.5, close: 1.5, vol: 1. } }
    #[test]
    fn merging_keeps_the_view() {
        let mut c = ChartRust::default();
        c.merge((10..20).map(b).collect());
        assert_eq!((c.bars.len(), c.right), (10, 14.0));
        c.merge(vec![b(19)]); // the bar in course again
        assert_eq!((c.bars.len(), c.right), (10, 14.0));
        c.merge(vec![b(20)]); // a new one, looking at the end: follows
        assert_eq!((c.bars.len(), c.right), (11, 15.0));
        c.right = 5.0;
        c.merge(vec![b(21)]); // looking at the past: stays
        assert_eq!((c.bars.len(), c.right), (12, 5.0));
        c.merge((5..12).map(b).collect()); // older ones: same bars on screen
        assert_eq!((c.bars.len(), c.right), (17, 10.0));
        assert!(c.bars.windows(2).all(|w| w[0].time < w[1].time));
        c.merge((40..50).map(b).collect()); // after a hole it starts again
        assert_eq!(c.bars.len(), 10);
    }
    #[test]
    fn scales() {
        for log in [false, true] {
            let s = Scale { log, lo: 10.0, hi: 1000.0 };
            assert!(s.at(1000.0).abs() < 1e-12 && (s.at(10.0) - 1.0).abs() < 1e-12);
            for p in [12.0, 100.0, 750.0, 2000.0] { assert!((s.price(s.at(p)) - p).abs() < 1e-6, "{p}"); }
            assert!(s.at(-5.0).is_finite());
        }
        assert!((Scale { log: true, lo: 10.0, hi: 1000.0 }.at(100.0) - 0.5).abs() < 1e-12);
    }
    #[test]
    fn older_bitcoin() {
        const D: i64 = 86_400_000;
        let mut c = ChartRust::default();
        (c.symbol, c.iv, c.specs) = ("BINANCE:BTCUSDT".into(), D, vec!["cvdd".into()]);
        c.chain.old = (0..30).map(|i| (i * D, [1.0; 4])).collect();
        c.merge((20..40).map(|i| Bar { time: i * D, open: 1., high: 2., low: 0.5, close: 1.5, vol: 1. }).collect());
        assert!(!c.prehistory()); // the exchange may have more
        c.whole = true;
        let at = c.right;
        assert!(c.prehistory() && !c.prehistory());
        assert_eq!((c.bars.len(), c.right), (40, at + 20.0));
        assert!(c.bars.windows(2).all(|w| w[1].time - w[0].time == D));
    }
    #[test]
    fn cvdd_only_for_bitcoin() {
        for s in ["BINANCE:BTCUSDT", "BINANCE:BTCUSDT.P", "HYPERLIQUID:BTC", "BINANCE:BTCUSDC"] { assert!(btc_usd(s), "{s}"); }
        for s in ["BINANCE:ETHUSDT", "BINANCE:ETHBTC", "BINANCE:BTCEUR", "HYPERLIQUID:HYPE"] { assert!(!btc_usd(s), "{s}"); }
    }
    #[test]
    fn steps() {
        assert_eq!((nice(0.7), nice(21.0), nice(260.0)), (1.0, 25.0, 500.0));
    }
}

fn round_to(v: f64, dec: usize) -> f64 { format!("{v:.dec$}").parse().unwrap_or(v) }
