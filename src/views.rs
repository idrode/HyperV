//! What each Hyperliquid view shows, as JSON with the texts already written.
//! `s` in a pair [text, s] is its tone: 1 up, -1 down, 0 none.

use serde_json::{json, Value};
use std::collections::HashMap;

use crate::fmt;
use crate::hlcalc as c;
use crate::market::{is_system, positions, Pair, Store, D1, H1, H4, M5};
use crate::net::num;

const NONE: &str = "—";
pub fn usd(v: f64) -> String { if v.is_finite() { format!("{} $", fmt::compact(v)) } else { NONE.into() } }
fn plus(v: f64, t: String) -> String { if v > 0.0 && t.bytes().any(|b| (b'1'..=b'9').contains(&b)) { format!("+{t}") } else { t } }
fn tone(v: f64) -> i32 { if v > 0.0 { 1 } else if v < 0.0 { -1 } else { 0 } }
fn usd2(v: Option<f64>) -> Value { v.map_or(json!([NONE, 0]), |v| json!([plus(v, usd(v)), tone(v)])) }
/// [text, tone]; `flip`: more is bad (funding: the longs pay)
fn pct(v: Option<f64>, d: usize, flip: bool) -> Value {
    v.filter(|v| v.is_finite()).map_or(json!([NONE, 0]), |v| json!([plus(v, format!("{} %", fmt::number(v, d))), if flip { -tone(v) } else { tone(v) }]))
}
fn px(v: f64) -> String { if v > 0.0 { fmt::price(v) } else { NONE.into() } }
fn age(ms: i64) -> String {
    let m = ms / 60_000;
    if m < 60 { format!("{m} min") } else if m < 48 * 60 { format!("{} h", m / 60) } else { format!("{} d", m / 1440) }
}
fn short(a: &str) -> String { if a.len() > 12 { format!("{}…{}", &a[..6], &a[a.len() - 4..]) } else { a.into() } }

pub fn view(s: &Store, name: &str, a: &Value, now: i64) -> Value {
    match name {
        "ranking" => ranking(s, a, now),
        "map" => map(s, a, now),
        "liq" => liq(s, a),
        "flow" => flow(s, a, now),
        "position" => position(s, now),
        "whales" => whales(s, a),
        "wallet" => wallet(s, a, now),
        "coins" => coins(s, a),
        "server" => json!({ "url": s.server, "note": s.server_note }),
        _ => Value::Null,
    }
}

fn coins(s: &Store, a: &Value) -> Value {
    let q = a["q"].as_str().unwrap_or("").to_uppercase();
    let mut v: Vec<&Pair> = s.pairs.iter().filter(|p| p.asset > 0 || p.ctx.mark > 0.0).filter(|p| p.name.to_uppercase().contains(&q)).collect();
    v.sort_by(|a, b| b.name.to_uppercase().starts_with(&q).cmp(&a.name.to_uppercase().starts_with(&q)).then(b.oi_usd().total_cmp(&a.oi_usd())));
    json!(v.iter().map(|p| &p.name).collect::<Vec<_>>())
}

/// Nothing (None) always at the end, whatever the order
fn by(a: Option<f64>, b: Option<f64>, desc: bool) -> std::cmp::Ordering {
    match (a, b) {
        (Some(a), Some(b)) => if desc { b.total_cmp(&a) } else { a.total_cmp(&b) },
        (None, None) => std::cmp::Ordering::Equal,
        (None, _) => std::cmp::Ordering::Greater,
        _ => std::cmp::Ordering::Less,
    }
}
fn ranking(s: &Store, a: &Value, now: i64) -> Value {
    let (sort, desc) = (a["sort"].as_str().unwrap_or("oi"), a["desc"].as_bool().unwrap_or(true));
    let q = a["q"].as_str().unwrap_or("").trim().to_uppercase();
    let key = |p: &Pair| match sort {
        "px" => Some(p.mid), "chg" => p.chg(), "apr" => Some(p.apr()), "prem" => p.prem(), "vol" => Some(p.ctx.vol),
        "d5" => p.oi_pct(M5, now), "d1h" => p.oi_pct(H1, now), _ => Some(p.oi_usd()),
    }.filter(|v| v.is_finite());
    let mut v: Vec<(Option<f64>, &Pair)> = s.pairs.iter().filter(|p| p.ctx.mark > 0.0).map(|p| (key(p), p)).collect();
    let total = v.len();
    if sort == "coin" { v.sort_by(|a, b| { let o = a.1.name.to_lowercase().cmp(&b.1.name.to_lowercase()); if desc { o.reverse() } else { o } }); }
    else { v.sort_by(|a, b| by(a.0, b.0, desc).then_with(|| a.1.name.cmp(&b.1.name))); }
    if !q.is_empty() {
        v.retain(|p| p.1.name.to_uppercase().contains(&q));
        v.sort_by_key(|p| !p.1.name.to_uppercase().starts_with(&q));
    }
    let rows: Vec<Value> = v.iter().map(|(_, p)| {
        let r = c::regime(p.px_pct(H1, now), p.oi_pct(H1, now));
        json!({ "n": p.name, "lev": format!("{}x", p.max_lev), "px": px(p.mid), "chg": pct(p.chg(), 2, false), "apr": pct(Some(p.apr()), 1, true),
            "prem": p.prem().map_or(json!([NONE, 0]), |v| json!([plus(v, format!("{} pb", fmt::number(v, 1))), -tone(v)])),
            "oi": usd(p.oi_usd()), "vol": usd(p.ctx.vol), "d5": pct(p.oi_pct(M5, now), 2, false), "d1": pct(p.oi_pct(H1, now), 2, false), "reg": [r.0, r.1] })
    }).collect();
    json!({ "total": total, "error": s.error, "rows": rows })
}

fn map(s: &Store, a: &Value, now: i64) -> Value {
    let mut v: Vec<&Pair> = s.pairs.iter().filter(|p| p.oi_usd() > 0.0).collect();
    v.sort_by(|a, b| b.oi_usd().total_cmp(&a.oi_usd()));
    v.truncate(30);
    // by the root: the small ones can still be read
    let w: Vec<f64> = v.iter().map(|p| p.oi_usd().sqrt()).collect();
    let r = c::treemap(&w, a["w"].as_f64().unwrap_or(0.0), a["h"].as_f64().unwrap_or(0.0));
    json!(v.iter().zip(r).map(|(p, r)| {
        let (t, txt) = match a["m"].as_str().unwrap_or("apr") {
            "apr" => (-p.apr() / 50.0, format!("{} %", plus(p.apr(), fmt::number(p.apr(), 1)))),
            "d1h" => p.oi_pct(H1, now).map_or((0.0, NONE.into()), |d| (d / 5.0, format!("{} %", plus(d, fmt::number(d, 2))))),
            _ => p.chg().map_or((0.0, NONE.into()), |d| (d / 10.0, format!("{} %", plus(d, fmt::number(d, 2))))),
        };
        json!({ "n": p.name, "v": txt, "oi": usd(p.oi_usd()), "t": t.clamp(-1.0, 1.0), "r": r })
    }).collect::<Vec<_>>())
}

fn liq(s: &Store, a: &Value) -> Value {
    let range = a["range"].as_f64().unwrap_or(0.15);
    let n = a["n"].as_u64().unwrap_or(40).clamp(10, 200) as usize;
    let Some(p) = s.pair(&s.sel).filter(|p| p.ctx.mark > 0.0) else { return json!({ "note": "Cargando…" }) };
    let e = &s.extra;
    if e.coin != p.name || e.interval != s.interval { return json!({ "note": "Cargando velas…" }); }
    if !e.error.is_empty() { return json!({ "note": e.error }); }
    let b = s.estimate(p, n, range);
    let max = b.iter().map(|x| x.long + x.short + x.whale).fold(1e-9, f64::max);
    let rows: Vec<Value> = b.iter().rev().map(|x| {
        let t = x.long + x.short + x.whale;
        json!({ "px": px(x.px), "l": x.long / max, "s": x.short / max, "w": x.whale / max, "t": if t > max * 0.04 { usd(t) } else { String::new() } })
    }).collect();
    let bars = s.oi_bars();
    let dens = match c::density(&bars) {
        None => json!({ "note": format!("Densidad por saltos del open interest: hacen falta {} velas de {} con historial y hay {}. {}", c::DENS_MIN, e.interval, bars.len(),
            if s.server.is_empty() { "El historial lo da tu servidor de OI (se pone en Ranking)." } else if s.served.contains(&p.name) { "Prueba con velas más cortas." } else { "Tu servidor no registra esta moneda." }) }),
        Some(d) => {
            let top = c::top_bins(&d, p.mid, 12);
            let m = top.first().map_or(1, |t| t.1).max(1) as f64;
            json!({ "info": format!("{} velas · {} con apertura anómala · {} niveles vivos", bars.len(), d.odd, d.alive),
                "rows": top.iter().map(|(y, k)| json!({ "px": px(*y), "d": pct(Some((y / p.mid - 1.0) * 100.0), 2, false), "k": k, "f": *k as f64 / m })).collect::<Vec<_>>() })
        }
    };
    json!({ "rows": rows, "mark": px(p.mid), "title": format!("OI {} · {} velas de {}", usd(p.oi_usd()), e.candles.len(), e.interval), "dens": dens })
}

fn flow(s: &Store, a: &Value, now: i64) -> Value {
    let win = match a["win"].as_str() { Some("h4") => H4, Some("d1") => D1, _ => H1 };
    let (sort, desc) = (a["sort"].as_str().unwrap_or("rot"), a["desc"].as_bool().unwrap_or(true));
    let mut v: Vec<(Option<f64>, &Pair)> = s.pairs.iter().filter(|p| p.ctx.mark > 0.0).map(|p| (match sort {
        "fuel" => s.fuel(p).and_then(c::asym),
        "conf" => c::confluence(s.score(p, now), s.fuel(p).and_then(c::asym)),
        _ => p.oi_flow(win, now).map(f64::abs),
    }, p)).collect();
    v.sort_by(|a, b| by(a.0, b.0, desc).then(b.1.oi_usd().total_cmp(&a.1.oi_usd())));
    v.truncate(120);
    let any = s.pairs.iter().any(|p| p.oi_flow(H1, now).is_some());
    json!({ "note": if any { "" } else { "Acumulando historial de open interest…" }, "rows": v.iter().map(|(_, p)| {
        let ratio = p.vol_ratio(win, now);
        let wl = s.whale_long(&p.name);
        let sc = s.score(p, now);
        json!({ "n": p.name, "u": usd2(p.oi_flow(win, now)), "p": pct(p.oi_pct_slow(win, now), 1, false), "vol": ratio.map_or(NONE.into(), |r| format!("{}×", fmt::number(r, 1))),
            "act": c::activity(p.oi_pct_slow(win, now), ratio),
            "wl": wl.map_or(json!([NONE, 0]), |w| json!([format!("{} % L", fmt::number(w, 0)), if w >= c::WHALE_EXTREME { 1 } else if w <= 100.0 - c::WHALE_EXTREME { -1 } else { 0 }])),
            "bull": sc.bull, "bear": sc.bear, "of": sc.avail })
    }).collect::<Vec<_>>() })
}

/// The panel of the chosen coin: lines of [label, [[text, tone]...], warning, its tone]
fn position(s: &Store, now: i64) -> Value {
    let Some(p) = s.pair(&s.sel).filter(|p| p.ctx.mark > 0.0) else { return Value::Null };
    let mut out: Vec<Value> = vec![];
    let hi = c::PCTL_EXTREME;
    let pc = s.pctl(p);
    out.push(json!(["Funding", [pct(Some(p.ctx.funding * 100.0), 4, true), ["/h ·", 0], pct(Some(p.apr()), 1, true), ["anual", 0],
        [pc.map_or("· percentil: cargando…".into(), |v| format!("· percentil {} en 30 d", fmt::number(v, 0))), 0]],
        pc.map_or("", |v| if v >= hi { "Multitud en largo" } else if v <= 100.0 - hi { "Multitud en corto" } else { "" }), pc.map_or(0, |v| if v >= hi { -1 } else { 1 })]));
    let mean = p.prem_mean(H1, now);
    let pb = |v: Option<f64>, none: &str| v.map_or(json!([none, 0]), |v| json!([plus(v, format!("{} pb", fmt::number(v, 1))), -tone(v)]));
    out.push(json!(["Premium", [pb(p.prem(), NONE), ["· media 1 h", 0], pb(mean, "acumulando…")],
        mean.map_or("", |m| if m >= c::PREMIUM_EXTREME { "Presión compradora" } else if m <= -c::PREMIUM_EXTREME { "Presión vendedora" } else { "" }), mean.map_or(0, |m| -tone(m))]));
    out.push(match s.whale_split(&p.name).filter(|w| w.0 + w.1 > 0.0) {
        Some((l, h)) => {
            let f = l / (l + h) * 100.0;
            let w = match pc { Some(v) if v >= hi && f < 50.0 => ("Ballenas contra la multitud: bajista", -1), Some(v) if v <= 100.0 - hi && f > 50.0 => ("Ballenas contra la multitud: alcista", 1), _ => ("", 0) };
            json!(["Ballenas", [[usd(l), 1], ["largo ·", 0], [usd(h), -1], [format!("corto · {} % largo", fmt::number(f, 0)), 0]], w.0, w.1])
        }
        None => json!(["Ballenas", [[if s.whales.is_empty() { s.whale_note.as_str() } else { "Ninguna en esta moneda" }, 0]], "", 0]),
    });
    out.push(match s.fuel(p) {
        Some((b, u)) => {
            let w = if b > 0.0 && b >= u * c::LIQ_RATIO { ("Menor resistencia: abajo", -1) } else if u > 0.0 && u >= b * c::LIQ_RATIO { ("Menor resistencia: arriba", 1) } else { ("", 0) };
            json!(["Liqs. ±3 %", [["abajo", 0], [usd(b), -1], ["· arriba", 0], [usd(u), 1], ["(estimado)", 0]], w.0, w.1])
        }
        None => json!(["Liqs. ±3 %", [["cargando velas…", 0]], "", 0]),
    });
    if s.cvd.coin == p.name {
        let mut t = vec![usd2(Some(s.cvd.cum)), json!([format!("en {}{}", age(now - s.cvd.since), if s.cvd.server { "" } else { " (en vivo)" }), 0])];
        match s.cvd_window(p, now) {
            Some((d, x)) => { t.push(json!(["· 15 min", 0])); t.push(usd2(Some(d))); t.push(json!(["con precio", 0])); t.push(pct(Some(x), 2, false)); }
            None => t.push(json!(["· 15 min: acumulando…", 0])),
        }
        let g = s.cvd_signal(p, now).unwrap_or(0);
        out.push(json!(["CVD", t, match g { 1 => "Absorción de compras (techo)", -1 => "Absorción de ventas (suelo)", _ => "" }, -g]));
    }
    let sc = s.score(p, now);
    out.push(if sc.avail > 0 { json!(["Score", [[format!("{} alcistas", sc.bull), 1], ["·", 0], [format!("{} bajistas", sc.bear), -1], [format!("de {} con dato", sc.avail), 0]], "", 0]) } else { json!(["Score", [["sin datos todavía", 0]], "", 0]) });
    json!({ "coin": p.name, "px": px(p.mid), "lines": out })
}

fn whales(s: &Store, a: &Value) -> Value {
    let q = a["coin"].as_str().unwrap_or("").to_uppercase();
    let sort = a["sort"].as_str().unwrap_or("ntl");
    let mut by_coin: HashMap<&str, (f64, f64)> = HashMap::new();
    for p in s.whales.iter().flat_map(|w| &w.pos) { let e = by_coin.entry(&p.coin).or_default(); if p.szi >= 0.0 { e.0 += p.value } else { e.1 += p.value } }
    let mut top: Vec<_> = by_coin.into_iter().collect();
    top.sort_by(|a, b| (b.1 .0 + b.1 .1).total_cmp(&(a.1 .0 + a.1 .1)).then(a.0.cmp(b.0)));
    let total = |i: usize| s.whales[i].pos.iter().map(|p| p.upnl).sum::<f64>();
    let mut v: Vec<(usize, usize)> = s.whales.iter().enumerate().flat_map(|(i, w)| w.pos.iter().enumerate().map(move |(j, p)| (i, j, p))).filter(|x| q.is_empty() || x.2.coin.to_uppercase() == q).map(|x| (x.0, x.1)).collect();
    let val = |x: &(usize, usize)| s.whales[x.0].pos[x.1].value;
    match sort {
        "ntl" => v.sort_by(|a, b| val(b).total_cmp(&val(a))),
        _ => v.sort_by(|a, b| { let (x, y) = (total(a.0), total(b.0)); (if sort == "worst" { x.total_cmp(&y) } else { y.total_cmp(&x) }).then(a.0.cmp(&b.0)).then(val(b).total_cmp(&val(a))) }),
    }
    v.truncate(300);
    json!({ "note": if s.whale_note.is_empty() { "Conectando…" } else { &s.whale_note },
        "top": top.iter().take(10).map(|(c, (l, h))| json!({ "n": c, "v": usd(l + h), "l": l / (l + h) })).collect::<Vec<_>>(),
        "rows": v.iter().map(|(i, j)| {
            let (w, p) = (&s.whales[*i], &s.whales[*i].pos[*j]);
            json!({ "addr": w.addr, "who": short(&w.addr), "acc": usd(w.value), "n": p.coin, "long": p.szi >= 0.0, "v": usd(p.value), "in": px(p.entry), "liq": px(p.liq),
                "lev": format!("{}x", p.lev), "pnl": usd2(Some(p.upnl)), "roe": pct(Some(p.roe * 100.0), 1, false), "sum": usd2(Some(total(*i))) })
        }).collect::<Vec<_>>() })
}

/// When a position was opened, from the fills: (time, certain?)
fn opened(fills: &[Value], coin: &str) -> Option<(i64, bool)> {
    let mut v: Vec<&Value> = fills.iter().filter(|f| f["coin"] == coin).collect();
    v.sort_by_key(|f| -f["time"].as_i64().unwrap_or(0));
    for f in &v {
        let was = num(&f["startPosition"]);
        let then = was + num(&f["sz"]) * if f["side"] == "B" { 1.0 } else { -1.0 };
        if (was.abs() < 1e-12 && then.abs() > 0.0) || (was != 0.0 && then != 0.0 && then.signum() != was.signum()) { return Some((f["time"].as_i64()?, true)); }
    }
    Some((v.last()?["time"].as_i64()?, false))
}
struct Move { other: String, incoming: bool, usd: f64, time: i64 }
fn transfer(e: &Value, me: &str) -> Option<Move> {
    let d = &e["delta"];
    let usd = match d["type"].as_str()? { "internalTransfer" | "subAccountTransfer" => num(&d["usdc"]), "spotTransfer" | "send" => num(&d["usdcValue"]), _ => return None };
    let (from, to) = (d["user"].as_str()?.to_lowercase(), d["destination"].as_str()?.to_lowercase());
    if from == to { return None; }
    let incoming = to == me.to_lowercase();
    let other = if incoming { from } else { to };
    (!is_system(&other)).then(|| Move { other, incoming, usd: if usd.is_finite() { usd } else { 0.0 }, time: e["time"].as_i64().unwrap_or(0) })
}
fn day(ms: i64) -> String {
    use chrono::Datelike;
    let old = fmt::local(ms).year() != fmt::local(crate::net::now_ms()).year();
    fmt::full_time(ms, if old { D1 } else { 1 })
}

fn wallet(s: &Store, a: &Value, now: i64) -> Value {
    let w = &s.wallet;
    if w.addr.is_empty() { return json!({ "note": "Pega una dirección 0x… o toca una cuenta en Ballenas. Solo se mira: no hace falta conectar nada." }); }
    if w.state.is_null() { return json!({ "addr": w.addr, "note": if w.error.is_empty() { "Cargando…" } else { &w.error } }); }
    let (m, sort) = (&w.state["marginSummary"], a["sort"].as_str().unwrap_or("ntl"));
    let mut pos: Vec<_> = positions(&w.state).into_iter().map(|p| { let o = opened(&w.fills, &p.coin); (p, o) }).collect();
    pos.sort_by(|a, b| match sort { "age" => b.1.map(|o| o.0).cmp(&a.1.map(|o| o.0)), "roe" => b.0.roe.total_cmp(&a.0.roe), _ => b.0.value.abs().total_cmp(&a.0.value.abs()) });
    let usdc = w.spot["balances"].as_array().and_then(|b| b.iter().find(|b| b["coin"] == "USDC")).map_or(f64::NAN, |b| num(&b["total"]));
    let n = |f: &Value, k: &str| num(&f[k]);
    let closed: Vec<f64> = w.fills.iter().map(|f| n(f, "closedPnl")).filter(|v| *v != 0.0 && v.is_finite()).collect();
    let wins = closed.iter().filter(|v| **v > 0.0).count() as f64;
    let moves: Vec<Move> = w.moves.iter().filter_map(|e| transfer(e, &w.addr)).collect();
    let related = |incoming: bool| {
        let mut m: HashMap<&str, (u32, f64, i64)> = HashMap::new();
        for t in moves.iter().filter(|t| t.incoming == incoming) { let e = m.entry(&t.other).or_default(); e.0 += 1; e.1 += t.usd; e.2 = e.2.max(t.time); }
        let mut v: Vec<_> = m.into_iter().collect();
        v.sort_by(|a, b| b.1 .1.total_cmp(&a.1 .1).then(a.0.cmp(b.0)));
        v.iter().take(15).map(|(a, (k, u, t))| json!({ "addr": a, "who": short(a), "k": format!("{k}×"), "v": usd(*u), "t": day(*t) })).collect::<Vec<_>>()
    };
    json!({ "addr": w.addr, "who": short(&w.addr), "error": w.error,
        "stats": [["Valor de la cuenta", usd(n(m, "accountValue"))], ["Retirable", usd(n(&w.state, "withdrawable"))], ["Margen usado", usd(n(m, "totalMarginUsed"))],
            ["Posiciones", usd(n(m, "totalNtlPos"))], ["USDC en spot", usd(usdc)], ["Abiertas", pos.len().to_string()]],
        "pos": pos.iter().map(|(p, o)| {
            let mark = s.pair(&p.coin).map(|x| x.mid).filter(|m| *m > 0.0).unwrap_or(p.value / p.szi.abs());
            let dist = (p.liq > 0.0 && mark > 0.0).then(|| (mark - p.liq).abs() / mark * 100.0);
            json!({ "n": p.coin, "long": p.szi >= 0.0, "size": fmt::number(p.szi.abs(), if p.szi.abs() >= 1000.0 { 0 } else { 3 }), "v": usd(p.value), "in": px(p.entry), "mark": px(mark), "liq": px(p.liq),
                "dist": dist.map_or(json!([NONE, 0]), |d| json!([if d > 999.0 { ">999 %".into() } else { format!("{} %", fmt::number(d, 1)) }, if d < 5.0 { -1 } else if d < 15.0 { 2 } else { 0 }])),
                "lev": format!("{}x {}", p.lev, if p.cross { "cruzado" } else { "aislado" }), "pnl": usd2(Some(p.upnl)), "roe": pct(Some(p.roe * 100.0), 1, false),
                "fund": json!([usd(-p.funding), -tone(p.funding)]), "age": o.map_or(NONE.into(), |(t, sure)| format!("{}{}", if sure { "" } else { "≥ " }, age(now - t))), "new": o.is_some_and(|(t, sure)| sure && now - t < D1) })
        }).collect::<Vec<_>>(),
        "hist": [["Operaciones", w.fills.len().to_string()], ["Cierres", closed.len().to_string()], ["Aciertos", if closed.is_empty() { NONE.into() } else { format!("{} %", fmt::number(wins / closed.len() as f64 * 100.0, 0)) }],
            ["Ganado", usd(closed.iter().sum())], ["Comisiones", usd(w.fills.iter().map(|f| n(f, "fee")).filter(|v| v.is_finite()).sum())], ["Desde", w.fills.last().map_or(NONE.into(), |f| day(f["time"].as_i64().unwrap_or(0)))]],
        "fills": w.fills.iter().take(25).map(|f| { let d = f["dir"].as_str().unwrap_or(""); let g = n(f, "closedPnl");
            json!({ "t": day(f["time"].as_i64().unwrap_or(0)), "n": f["coin"], "dir": [spanish(d), if d.contains("Long") || d.contains("Buy") { 1 } else { -1 }], "px": px(n(f, "px")), "sz": f["sz"], "pnl": if g != 0.0 { usd2(Some(g)) } else { json!(["", 0]) } }) }).collect::<Vec<_>>(),
        "from": related(true), "to": related(false) })
}
fn spanish(d: &str) -> &str {
    match d { "Open Long" => "Abre largo", "Close Long" => "Cierra largo", "Open Short" => "Abre corto", "Close Short" => "Cierra corto", "Long > Short" => "Largo a corto", "Short > Long" => "Corto a largo", "Buy" => "Compra", "Sell" => "Venta", d => d }
}
