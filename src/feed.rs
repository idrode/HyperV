//! For the home screen's widgets (Quickshell), without a window:
//!   --feed SYMBOL...   a line of JSON at each change:
//!                      { symbol: {base, quote, kind, last, pct, up, vol, spark: [24 h of closes]} }
//!   --symbols          { list: the watchlist, all: every symbol }, each [symbol, base, quote, kind]
//! With the screen off it closes every connection until it is on again.

use std::collections::HashMap;
use std::io::Write;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{json, Value};

use crate::{hub, net};

pub fn symbols() {
    let row = |s: &String| { let (b, q) = net::split_pair(s); json!([s, b, q, net::kind(s)]) };
    let v = json!({ "list": hub::saved().iter().map(row).collect::<Vec<_>>(), "all": net::all_symbols().iter().map(row).collect::<Vec<_>>() });
    let _ = writeln!(std::io::stdout(), "{v}");
}

pub fn feed(all: &[String]) {
    let data: hub::Prices = Default::default();
    let sparks: Arc<Mutex<HashMap<String, Vec<f64>>>> = Default::default();
    loop {
        while !net::screen_on() {
            std::thread::sleep(Duration::from_secs(1));
        }
        let stop: net::Stop = Default::default();
        hub::track(all, &data, &stop);
        {
            let (all, data, sparks, stop) = (all.to_vec(), data.clone(), sparks.clone(), stop.clone());
            std::thread::spawn(move || {
                while !stop.load(Ordering::Relaxed) {
                    let mut missing = false;
                    for s in &all {
                        if stop.load(Ordering::Relaxed) {
                            return;
                        }
                        match net::bars(s, "30m", None, 48) {
                            Ok(b) if !b.is_empty() => {
                                sparks.lock().unwrap().insert(s.clone(), b.iter().map(|b| b.close).collect());
                                data.lock().unwrap().1 = true;
                            }
                            _ => missing = true,
                        }
                    }
                    net::wait(&stop, if missing { 15_000 } else { 300_000 });
                }
            });
        }
        while net::screen_on() {
            let line = {
                let mut d = data.lock().unwrap();
                std::mem::take(&mut d.1).then(|| {
                    let sp = sparks.lock().unwrap();
                    Value::Object(all.iter().filter_map(|s| {
                        let v = d.0.get(s)?;
                        let mut o = hub::shown(v);
                        let (b, q) = net::split_pair(s);
                        o["base"] = json!(b);
                        o["quote"] = json!(q);
                        o["kind"] = json!(net::kind(s));
                        o["spark"] = json!(sp.get(s));
                        Some((s.clone(), o))
                    }).collect()).to_string()
                })
            };
            if let Some(l) = line {
                let mut out = std::io::stdout().lock();
                if writeln!(out, "{l}").and_then(|_| out.flush()).is_err() {
                    return; // the shell is gone
                }
            }
            std::thread::sleep(Duration::from_millis(700));
        }
        stop.store(true, Ordering::Relaxed);
        net::hang_up();
    }
}
