//! Price alerts: a list in ~/.config/hyperv-nativa/alerts.json that the app
//! edits and `--alerts` watches (the phone's shell starts it while one is
//! waiting). With the screen off it keeps no connection; when it is on again
//! the highs and lows since the alert was made tell if the price went through.

use std::collections::BTreeSet;
use std::process::Command;
use std::time::Duration;

use serde_json::{json, Value};

use crate::calc::Bar;
use crate::net::{self, Res};
use crate::{fmt, hub};

fn file() -> std::path::PathBuf { hub::file().with_file_name("alerts.json") }
pub fn all() -> Vec<Value> { std::fs::read_to_string(file()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default() }
/// The app and the watcher write the same file: one at a time
pub fn change(f: impl FnOnce(&mut Vec<Value>)) -> Res<()> {
    let p = file();
    let go = || -> std::io::Result<()> {
        std::fs::create_dir_all(p.parent().unwrap())?;
        let guard = std::fs::File::create(p.with_extension("lock"))?;
        guard.lock()?;
        let mut v = all();
        f(&mut v);
        let tmp = p.with_extension("tmp");
        std::fs::write(&tmp, format!("{:#}", json!(v)))?;
        std::fs::rename(&tmp, &p)
    };
    go().map_err(|e| format!("no se pudo guardar el aviso: {e}"))
}
/// `now`: the price at this moment, that says from which side it will come
pub fn add(sym: &str, price: f64, now: f64) -> Res<()> {
    if !(price > 0.0) { return Err("precio no válido".into()); }
    if !(now > 0.0) { return Err("aún no sé el precio de ahora".into()); }
    if price == now { return Err("el precio ya está ahí".into()); }
    if all().len() >= 40 { return Err("ya hay 40 avisos: borra alguno".into()); }
    change(|v| v.push(json!({ "id": net::now_ms(), "symbol": sym, "price": price, "up": price > now, "made": net::now_ms(), "hit": null })))
}
pub fn view() -> Value {
    let mut v = all();
    v.sort_by_key(|a| (!a["hit"].is_null(), -a["hit"].as_i64().unwrap_or(0), -a["made"].as_i64().unwrap_or(0)));
    json!(v.iter().map(|a| {
        let s = a["symbol"].as_str().unwrap_or("");
        let (b, q) = net::split_pair(s);
        let p = a["price"].as_f64().unwrap_or(0.0);
        json!({ "id": a["id"], "symbol": s, "base": b, "quote": q, "kind": net::kind(s), "raw": p, "up": a["up"], "waiting": a["hit"].is_null(),
            "text": format!("{} {}", if a["up"] == true { "Sube a" } else { "Baja a" }, fmt::price(p)),
            "when": if let Some(t) = a["hit"].as_i64() { format!("Saltó el {}", fmt::full_time(t, 1)) } else { format!("Puesto el {}", fmt::full_time(a["made"].as_i64().unwrap_or(0), 1)) } })
    }).collect::<Vec<_>>())
}

/// When did the price reach it? Of the bar in which it was made, only its close counts.
fn reached(a: &Value, bars: &[Bar]) -> Option<i64> {
    let (p, up, made) = (a["price"].as_f64()?, a["up"] == true, a["made"].as_i64()?);
    bars.iter().find(|b| {
        let (hi, lo) = if b.time > made { (b.high, b.low) } else { (b.close, b.close) };
        b.time > made - 60_000 && if up { hi >= p } else { lo <= p }
    }).map(|b| b.time)
}
fn since(sym: &str, from: i64) -> Res<Vec<Bar>> {
    let now = net::now_ms();
    let mins = (now - from) / 60_000 + 2;
    if mins <= 900 { return net::bars(sym, "1m", None, mins.max(3)); }
    // days without looking: hours, and the last minutes
    let mut v = net::bars(sym, "1h", None, (mins / 60 + 2).min(1000))?;
    v.retain(|b| b.time > from);
    v.extend(net::bars(sym, "1m", None, 3)?);
    Ok(v)
}
fn notify(a: &Value, last: f64) {
    let s = a["symbol"].as_str().unwrap_or("");
    let (b, _) = net::split_pair(s);
    let title = format!("{b} {} {}", if a["up"] == true { "ha subido a" } else { "ha bajado a" }, fmt::price(a["price"].as_f64().unwrap_or(0.0)));
    let body = format!("Ahora {} · {}", fmt::price(last), net::kind(s));
    let q = |s: &str| format!("'{}'", s.replace('\\', "\\\\").replace('\'', "\\'"));
    let ok = Command::new("gdbus").args(["call", "--session", "--dest", "org.freedesktop.Notifications", "--object-path", "/org/freedesktop/Notifications", "--method", "org.freedesktop.Notifications.Notify",
        &q("hyperV"), "uint32 0", &q("hyperv"), &q(&title), &q(&body), "@as []", &format!("{{'x-nx769j-hyperv': <{}>, 'desktop-entry': <'hyperv-nativa'>}}", q(s)), "int32 -1"]).output();
    match ok {
        Ok(o) if o.status.success() => {}
        Ok(o) => eprintln!("hyperv: aviso sin mostrar: {}", String::from_utf8_lossy(&o.stderr).trim()),
        Err(e) => eprintln!("hyperv: gdbus: {e}"),
    }
    println!("{title}. {body}");
}
/// Until no alert is waiting
pub fn watch() {
    let mut seen: std::collections::HashMap<String, i64> = Default::default(); // looked at whole until then
    loop {
        while !net::screen_on() { net::hang_up(); std::thread::sleep(Duration::from_secs(1)); }
        let list: Vec<Value> = all().into_iter().filter(|a| a["hit"].is_null()).collect();
        if list.is_empty() { return; }
        for s in list.iter().filter_map(|a| a["symbol"].as_str()).collect::<BTreeSet<_>>() {
            let mine: Vec<&Value> = list.iter().filter(|a| a["symbol"] == s).collect();
            let made = |a: &Value| a["made"].as_i64().unwrap_or(0);
            let from = mine.iter().map(|a| made(a).max(seen.get(s).copied().unwrap_or(0) - 120_000)).min().unwrap();
            let t = net::now_ms();
            let Ok(b) = since(s, from) else { continue };
            let Some(last) = b.last().map(|b| b.close) else { continue };
            seen.insert(s.into(), t);
            for a in mine {
                let Some(at) = reached(a, &b) else { continue };
                // marked before it is told: never twice; erased meanwhile: not at all
                let mut there = false;
                let r = change(|v| for x in v.iter_mut().filter(|x| x["id"] == a["id"] && x["hit"].is_null()) { x["hit"] = json!(at.max(made(a))); there = true });
                if r.is_ok() && there { notify(a, last); }
            }
        }
        for _ in 0..10 { if !net::screen_on() { break; } std::thread::sleep(Duration::from_secs(1)); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn through() {
        let bar = |time, high, low, close| Bar { time, open: close, high, low, close, vol: 0.0 };
        let b = [bar(0, 110.0, 80.0, 100.0), bar(60_000, 104.0, 97.0, 101.0), bar(120_000, 106.0, 100.0, 102.0)];
        let a = |price: f64, up: bool| reached(&json!({ "price": price, "up": up, "made": 30_000 }), &b);
        assert_eq!(a(105.0, true), Some(120_000));
        assert_eq!(a(108.0, true), None); // before it was made
        assert_eq!(a(97.5, false), Some(60_000));
        assert_eq!(a(90.0, false), None);
    }
}
