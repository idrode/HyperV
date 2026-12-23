//! `Hub`, a QML singleton: the watchlist with its live prices, the symbol
//! search and what is remembered between runs.

use std::collections::HashMap;
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::QString;
use serde_json::{json, Value};

use crate::{fmt, net};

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
        /// JSON: { symbol: {last, pct, up, vol} }, at most 3 times a second
        #[qproperty(QString, prices)]
        /// JSON: the symbols of the list, in order
        #[qproperty(QString, list)]
        /// how many symbols the search knows (0: still loading)
        #[qproperty(i32, known)]
        /// "N SYMBOL": another start of the app (a widget, its icon) asks for it
        #[qproperty(QString, request)]
        /// grows when the logo of a coin arrives
        #[qproperty(i32, logos)]
        type Hub = super::HubRust;

        /// follow the list and also this symbol
        #[qinvokable]
        fn follow(self: Pin<&mut Hub>, symbol: &QString);
        #[qinvokable]
        fn pause(self: Pin<&mut Hub>);
        #[qinvokable]
        fn resume(self: Pin<&mut Hub>);
        #[qinvokable]
        fn toggle(self: Pin<&mut Hub>, symbol: &QString);
        /// JSON array of symbols; the first call loads them
        #[qinvokable]
        fn search(self: Pin<&mut Hub>, text: &QString) -> QString;
        #[qinvokable]
        fn setting(self: &Hub, key: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "setSetting"]
        fn set_setting(self: Pin<&mut Hub>, key: &QString, value: &QString);
        #[qinvokable]
        #[cxx_name = "screenOn"]
        fn screen_on(self: &Hub) -> bool;
        /// attend the other starts of the app
        /// list | add {symbol, price} | remove ID: the list, or "" and why not
        #[qinvokable]
        fn alert(self: &Hub, what: &QString, arg: &QString) -> QString;
        #[qinvokable]
        fn listen(self: Pin<&mut Hub>);
        /// the logo of a coin: file address, or "" (none, or on its way: see `logos`)
        #[qinvokable]
        fn logo(self: Pin<&mut Hub>, base: &QString) -> QString;
        /// JSON [base, quote, kind]
        #[qinvokable]
        fn describe(self: &Hub, symbol: &QString) -> QString;
    }
    impl cxx_qt::Threading for Hub {}
}

const DEFAULT: [&str; 7] = ["BINANCE:BTCUSDT", "BINANCE:ETHUSDT", "BINANCE:SOLUSDT", "BINANCE:BTCUSDT.P", "HYPERLIQUID:BTC", "HYPERLIQUID:ETH", "HYPERLIQUID:HYPE"];
pub type Prices = Arc<Mutex<(HashMap<String, [f64; 5]>, bool)>>;

pub struct HubRust {
    prices: QString,
    list: QString,
    known: i32,
    request: QString,
    logos: i32,
    state: Value,
    items: Vec<String>,
    extra: String,
    symbols: Vec<String>,
    asked: bool,
    stop: net::Stop,
    data: Prices,
}

/// Follows these symbols until `stop`: what arrives goes to `data` (and its flag up)
pub fn track(all: &[String], data: &Prices, stop: &net::Stop) {
    let put = |data: &Prices, k: String, v: [f64; 5]| {
        let mut d = data.lock().unwrap();
        d.0.insert(k, v);
        d.1 = true;
    };
    for perp in [false, true] {
        let kind = if perp { net::Venue::Perp } else { net::Venue::Spot };
        let pairs: Vec<String> = all.iter().map(|s| net::parse(s)).filter(|p| p.0 == kind).map(|p| p.1).collect();
        if pairs.is_empty() {
            continue;
        }
        let key = move |p: &str| format!("BINANCE:{p}{}", if perp { ".P" } else { "" });
        let (d, st) = (data.clone(), stop.clone());
        std::thread::spawn(move || {
            for p in &pairs {
                if st.load(Ordering::Relaxed) { return; }
                if let Ok(t) = net::ticker24(&key(p)) { put(&d, key(p), t); }
            }
            net::live_tickers(perp, &pairs, &st, |p, t| put(&d, key(p), t));
        });
    }
    let coins: Vec<String> = all.iter().map(|s| net::parse(s)).filter(|p| p.0 == net::Venue::Hl).map(|p| p.1).collect();
    if !coins.is_empty() {
        let (d, st) = (data.clone(), stop.clone());
        std::thread::spawn(move || {
            while !st.load(Ordering::Relaxed) {
                if let Ok(a) = net::hl_all() {
                    for (n, v) in a.into_iter().filter(|(n, _)| coins.contains(n)) { put(&d, format!("HYPERLIQUID:{n}"), v); }
                }
                net::wait(&st, 5000);
            }
        });
    }
}
/// The figures as they are shown
pub fn shown(v: &[f64; 5]) -> Value {
    let pct = (v[0] / v[1] - 1.0) * 100.0;
    json!({ "last": fmt::price(v[0]), "up": pct >= 0.0, "vol": fmt::compact(v[4]),
        "pct": format!("{}{} %", if pct > 0.0 { "+" } else { "" }, fmt::number(pct, 2)) })
}
/// The saved watchlist
pub fn saved() -> Vec<String> {
    HubRust::default().items
}

pub fn file() -> PathBuf {
    let base = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config"));
    base.join("hyperv-nativa/state.json")
}

impl Default for HubRust {
    fn default() -> Self {
        let state: Value = std::fs::read_to_string(file()).ok().and_then(|s| serde_json::from_str(&s).ok()).filter(Value::is_object).unwrap_or_else(|| json!({}));
        let items: Vec<String> = state["list"].as_array().map(|a| a.iter().filter_map(|v| v.as_str().map(String::from)).collect())
            .unwrap_or_else(|| DEFAULT.iter().map(|s| s.to_string()).collect());
        HubRust {
            prices: QString::from("{}"), list: QString::from(&json!(items).to_string()), known: 0, request: QString::default(), logos: 0, state, items, extra: String::new(),
            symbols: vec![], asked: false, stop: Arc::new(AtomicBool::new(true)), data: Default::default(),
        }
    }
}
impl HubRust {
    /// Written whole to one side and then moved: a cut never leaves half a file
    fn save(&self) {
        let f = file();
        let tmp = f.with_extension("tmp");
        let r = std::fs::create_dir_all(f.parent().unwrap()).and_then(|_| std::fs::write(&tmp, format!("{:#}", self.state))).and_then(|_| std::fs::rename(&tmp, &f));
        if let Err(e) = r {
            eprintln!("hyperv: no se pudo guardar {}: {e}", f.display());
        }
    }
}

impl qobject::Hub {
    fn follow(mut self: Pin<&mut Self>, symbol: &QString) {
        let s = symbol.to_string();
        if self.rust().extra != s || self.rust().stop.load(Ordering::Relaxed) {
            self.as_mut().rust_mut().extra = s;
            self.start();
        }
    }
    fn pause(self: Pin<&mut Self>) {
        self.rust().stop.store(true, Ordering::Relaxed);
        net::hang_up();
    }
    fn resume(self: Pin<&mut Self>) {
        if self.rust().stop.load(Ordering::Relaxed) {
            self.start();
        }
    }

    fn start(mut self: Pin<&mut Self>) {
        let stop: net::Stop = Default::default();
        let (all, data) = {
            let mut r = self.as_mut().rust_mut();
            r.stop.store(true, Ordering::Relaxed);
            r.stop = stop.clone();
            let mut all = r.items.clone();
            if !r.extra.is_empty() && !all.contains(&r.extra) {
                all.push(r.extra.clone());
            }
            (all, r.data.clone())
        };
        track(&all, &data, &stop);
        let qt = self.qt_thread();
        std::thread::spawn(move || {
            while !stop.load(Ordering::Relaxed) {
                let text = {
                    let mut d = data.lock().unwrap();
                    std::mem::take(&mut d.1).then(|| {
                        Value::Object(d.0.iter().map(|(k, v)| (k.clone(), shown(v))).collect()).to_string()
                    })
                };
                if let Some(t) = text {
                    if qt.queue(move |h| h.set_prices(QString::from(&t))).is_err() { return; }
                }
                net::wait(&stop, 350);
            }
        });
    }

    fn toggle(mut self: Pin<&mut Self>, symbol: &QString) {
        let s = symbol.to_string();
        let text = {
            let mut r = self.as_mut().rust_mut();
            if let Some(i) = r.items.iter().position(|x| *x == s) { r.items.remove(i); } else { r.items.push(s); }
            let list = json!(r.items);
            let text = list.to_string();
            r.state["list"] = list;
            r.save();
            text
        };
        self.as_mut().set_list(QString::from(&text));
        self.start();
    }

    fn search(mut self: Pin<&mut Self>, text: &QString) -> QString {
        if !self.rust().asked {
            self.as_mut().rust_mut().asked = true;
            let qt = self.qt_thread();
            std::thread::spawn(move || {
                let all = net::all_symbols();
                let _ = qt.queue(move |mut h| {
                    let mut r = h.as_mut().rust_mut();
                    r.asked = !all.is_empty(); // nothing came: ask again next time
                    let n = all.len() as i32;
                    r.symbols = all;
                    drop(r);
                    h.set_known(n);
                });
            });
        }
        QString::from(&json!(find(&self.rust().symbols, &text.to_string())).to_string())
    }

    fn setting(&self, key: &QString) -> QString {
        QString::from(self.rust().state["settings"][key.to_string()].as_str().unwrap_or(""))
    }
    fn set_setting(mut self: Pin<&mut Self>, key: &QString, value: &QString) {
        let (k, v) = (key.to_string(), value.to_string());
        let mut r = self.as_mut().rust_mut();
        if r.state["settings"][&k] != json!(v) {
            r.state["settings"][&k] = json!(v);
            r.save();
        }
    }
    fn alert(&self, what: &QString, arg: &QString) -> QString {
        let arg = arg.to_string();
        QString::from(&match what.to_string().as_str() {
            "add" => {
                let a: Value = serde_json::from_str(&arg).unwrap_or(Value::Null);
                let s = a["symbol"].as_str().unwrap_or("");
                let now = self.rust().data.lock().unwrap().0.get(s).map_or(0.0, |v| v[0]);
                match a["price"].as_f64().map(|p| Ok(Some(p))).unwrap_or_else(|| crate::funds::number(&a["price"])) {
                    Ok(p) => crate::alerts::add(s, p.unwrap_or(0.0), now).err().unwrap_or_default(),
                    Err(e) => e,
                }
            }
            "remove" => crate::alerts::change(|v| v.retain(|a| a["id"].to_string() != arg)).err().unwrap_or_default(),
            _ => crate::alerts::view().to_string(),
        })
    }
    fn screen_on(&self) -> bool {
        net::screen_on()
    }
    fn listen(self: Pin<&mut Self>) {
        let Some(path) = crate::single::path() else { return };
        let _ = std::fs::remove_file(&path);           // main() has checked that nobody answers there
        let Ok(l) = std::os::unix::net::UnixListener::bind(&path) else { return };
        let qt = self.qt_thread();
        std::thread::spawn(move || {
            for (n, c) in l.incoming().flatten().enumerate() {
                let mut s = String::new();
                use std::io::Read;
                let _ = c.set_read_timeout(Some(std::time::Duration::from_secs(1)));
                let _ = c.take(100).read_to_string(&mut s);
                if qt.queue(move |h| h.set_request(QString::from(&format!("{n} {s}")))).is_err() { return; }
            }
        });
    }
    fn logo(self: Pin<&mut Self>, base: &QString) -> QString {
        let qt = self.qt_thread();
        let p = crate::icons::get(&base.to_string(), move || qt.queue(|mut h| { let n = h.rust().logos + 1; h.as_mut().set_logos(n) }).is_ok());
        QString::from(&if p.is_empty() { p } else { format!("file://{p}") })
    }
    fn describe(&self, symbol: &QString) -> QString {
        let s = symbol.to_string();
        let (b, q) = net::split_pair(&s);
        QString::from(&json!([b, q, net::kind(&s)]).to_string())
    }
}

/// Same coin first, then those beginning so, then the rest; dollars before other pairs
fn find<'a>(all: &'a [String], text: &str) -> Vec<&'a String> {
    let q: String = text.to_uppercase().chars().filter(|c| c.is_alphanumeric()).collect();
    let mut hits: Vec<_> = all.iter().filter_map(|s| {
        let (b, quote) = net::split_pair(s);
        let (b, t) = (b.to_uppercase(), net::parse(s).1.to_uppercase());
        let usd = quote.starts_with("USD");
        let rank = if b == q { 0 } else if t == q { 1 } else if t.starts_with(&q) { 2 } else if t.contains(&q) { 3 } else { return None };
        Some(((!usd && rank != 1, rank, t.len()), s))
    }).collect();
    hits.sort_by_key(|h| h.0);
    hits.into_iter().take(60).map(|h| h.1).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn search_order() {
        let all: Vec<String> = ["BINANCE:ETHBTC", "BINANCE:BTCDOMUSDT.P", "BINANCE:BTCUSDT", "HYPERLIQUID:BTC", "BINANCE:WBTCUSDT"].iter().map(|s| s.to_string()).collect();
        let r = find(&all, "btc");
        assert_eq!(r[0], "HYPERLIQUID:BTC");
        assert_eq!(r[1], "BINANCE:BTCUSDT");
        assert_eq!(r[4], "BINANCE:ETHBTC");
        assert_eq!(find(&all, "btc/usdt")[0], "BINANCE:BTCUSDT");
    }
}
