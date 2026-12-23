//! The logos of the coins: downloaded once (Binance's, else Hyperliquid's),
//! made round and kept in `~/.cache/hyperv-nativa/icons`. No logo: the letter.

use std::collections::{HashMap, VecDeque};
use std::io::Read;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use crate::net;

#[cxx::bridge]
mod ffi {
    unsafe extern "C++" {
        include!("roundicon.h");
        fn round_icon(data: &[u8], path: &str) -> bool;
    }
}

const WORKERS: usize = 4;
/// Without a logo today: ask again after this
const AGAIN: Duration = Duration::from_secs(30 * 86_400);

enum State {
    Asked,
    Have(String),
    None,
    /// the network failed: when
    Failed(Instant),
}
struct Icons {
    known: Option<HashMap<String, State>>,
    queue: VecDeque<String>,
    workers: usize,
}
static ICONS: Mutex<Icons> = Mutex::new(Icons { known: None, queue: VecDeque::new(), workers: 0 });

fn dir() -> PathBuf {
    std::env::var_os("XDG_CACHE_HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".cache")).join("hyperv-nativa/icons")
}

/// The coin itself: 1000PEPE, 1MBABYDOGE and kPEPE are bundles of it
fn plain(base: &str) -> &str {
    for p in ["1000000", "10000", "1000", "1M", "k"] {
        if let Some(r) = base.strip_prefix(p) {
            if r.starts_with(|c: char| c.is_ascii_uppercase()) { return r; }
        }
    }
    base
}
/// Only names that are safe in a path and in an address
fn valid(base: &str) -> bool {
    !base.is_empty() && base.len() <= 30 && base.chars().all(|c| c.is_ascii_alphanumeric() || c == ':')
}
fn addresses(base: &str) -> Vec<String> {
    let mut names = vec![base];
    if plain(base) != base { names.push(plain(base)); }
    let of = |f: fn(&str) -> String| names.iter().map(|n| f(n)).collect::<Vec<_>>();
    let mut all = if base.contains(':') { vec![] } else { of(|n| format!("https://bin.bnbstatic.com/static/assets/logos/{n}.png")) };
    all.extend(of(|n| format!("https://app.hyperliquid.xyz/coins/{n}.svg")));
    all
}

/// The picture's path, or "" for now; `ready` runs (in another thread) when one arrives
pub fn get(base: &str, ready: impl Fn() -> bool + Send + 'static) -> String {
    if !valid(base) { return String::new(); }
    let mut s = ICONS.lock().unwrap();
    let known = s.known.get_or_insert_with(HashMap::new);
    match known.get(base) {
        Some(State::Have(p)) => return p.clone(),
        Some(State::Asked | State::None) => return String::new(),
        Some(State::Failed(t)) if t.elapsed() < Duration::from_secs(60) => return String::new(),
        _ => {}
    }
    let f = dir().join(format!("{}.png", base.replace(':', "_")));
    if let Ok(m) = f.metadata() {
        // an empty file: there was none
        if m.len() > 0 {
            let p = f.to_string_lossy().into_owned();
            known.insert(base.into(), State::Have(p.clone()));
            return p;
        }
        if m.modified().ok().and_then(|t| t.elapsed().ok()).is_some_and(|a| a < AGAIN) {
            known.insert(base.into(), State::None);
            return String::new();
        }
    }
    known.insert(base.into(), State::Asked);
    s.queue.push_back(base.into());
    if s.workers < WORKERS {
        s.workers += 1;
        std::thread::spawn(move || work(ready));
    }
    String::new()
}

fn work(ready: impl Fn() -> bool) {
    loop {
        let base = {
            let mut s = ICONS.lock().unwrap();
            // the last asked for is what is on screen
            let Some(b) = s.queue.pop_back() else { s.workers -= 1; return };
            b
        };
        let state = fetch(&base).map_or_else(|_| State::Failed(Instant::now()), |p| p.map_or(State::None, State::Have));
        let have = matches!(state, State::Have(_));
        ICONS.lock().unwrap().known.get_or_insert_with(HashMap::new).insert(base, state);
        if have && !ready() {
            ICONS.lock().unwrap().workers -= 1;
            return;
        }
    }
}

fn fetch(base: &str) -> net::Res<Option<String>> {
    let f = dir().join(format!("{}.png", base.replace(':', "_")));
    std::fs::create_dir_all(dir()).map_err(|e| e.to_string())?;
    for u in addresses(base) {
        let Some(data) = net::picture(&u)? else { continue };
        // whole to one side and then moved
        let tmp = f.with_extension("tmp");
        if ffi::round_icon(&data, &tmp.to_string_lossy()) && std::fs::rename(&tmp, &f).is_ok() {
            return Ok(Some(f.to_string_lossy().into_owned()));
        }
    }
    let _ = std::fs::write(&f, "");
    Ok(None)
}

/// Is this a picture? (Hyperliquid answers its web page when there is none)
pub fn read(mut from: impl Read) -> net::Res<Option<Vec<u8>>> {
    let mut d = Vec::new();
    from.read_to_end(&mut d).map_err(|e| e.to_string())?;
    let head = String::from_utf8_lossy(&d[..d.len().min(600)]).to_lowercase();
    Ok((d.starts_with(b"\x89PNG") || d.starts_with(b"\xff\xd8\xff") || (head.contains("<svg") && !head.contains("<html"))).then_some(d))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn names() {
        assert_eq!((plain("1000PEPE"), plain("kPEPE"), plain("1MBABYDOGE"), plain("1INCH"), plain("BTC")), ("PEPE", "PEPE", "BABYDOGE", "1INCH", "BTC"));
        assert!(valid("BTC") && valid("xyz:TSLA") && !valid("../a") && !valid("") && !valid("币"));
        assert_eq!(addresses("kPEPE").len(), 4);
        assert_eq!(addresses("xyz:TSLA"), ["https://app.hyperliquid.xyz/coins/xyz:TSLA.svg"]);
    }
    #[test]
    fn pictures() {
        assert!(read(&b"<!DOCTYPE html><html><svg/></html>"[..]).unwrap().is_none());
        assert!(read(&b"<svg xmlns='x'></svg>"[..]).unwrap().is_some());
        assert!(read(&b"\x89PNG\r\n"[..]).unwrap().is_some());
    }
    #[test]
    fn rounds() {
        let f = std::env::temp_dir().join(format!("hyperv-icon-{}.png", std::process::id()));
        let svg = b"<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 10 10'><rect width='10' height='10' fill='#ff0000'/></svg>";
        assert!(ffi::round_icon(svg, &f.to_string_lossy()));
        assert!(!ffi::round_icon(b"nothing", &f.to_string_lossy()));
        assert!(std::fs::read(&f).unwrap().starts_with(b"\x89PNG"));
        std::fs::remove_file(f).unwrap();
    }
}
