//! hyperV, native: QML on top (qml/), Rust below. chart.rs is the chart,
//! hub.rs the list and settings, net.rs the exchanges, calc.rs the indicators.

mod calc;
mod chart;
mod draw;
mod feed;
mod alerts;
mod fmt;
mod foot;
mod hlcalc;
mod hub;
mod icons;
mod ind;
mod market;
mod funds;
mod net;
mod onchain;
mod script;
mod sign;
mod single;
mod vault;
mod views;
mod wc;

use cxx_qt_lib::{QGuiApplication, QQmlApplicationEngine, QString, QUrl};

/// What the indicators give, with their input, to compare with hyperV's own code
fn dump(sym: &str, tf: &str) -> net::Res<serde_json::Value> {
    use serde_json::json;
    let (bars, iv) = (net::bars(sym, tf, None, 1000)?, net::tf_ms(tf));
    let period = net::oi_period(iv).ok_or("sin OI en esa vela")?;
    let pair = net::oi_pair(sym, period)?.ok_or("sin perpetuo")?;
    let mut map = std::collections::HashMap::new();
    net::oi_history(&pair, period, bars[0].time.max(net::now_ms() - 30 * 86_400_000 + iv), &Default::default(), |r| map.extend(r))?;
    let oi: Vec<Option<f64>> = bars.iter().map(|b| map.get(&(b.time + iv)).copied()).collect();
    let levels = calc::liquidations(&bars, &oi);
    Ok(json!({
        "bars": bars.iter().map(|b| json!({ "time": b.time, "open": b.open, "high": b.high, "low": b.low, "close": b.close })).collect::<Vec<_>>(),
        "oi": oi, "rsi": calc::rsi_mod(&bars, 20, 2.0).iter().map(|v| v.is_finite().then_some(*v)).collect::<Vec<_>>(),
        "levels": levels.iter().map(|l| json!([l.i, l.end, l.y, l.usd])).collect::<Vec<_>>(),
    }))
}

#[allow(deprecated)] // ring: small and quick to build; aws-lc needs cmake
fn main() {
    let _ = rustls::crypto::ring::default_provider().install_default();
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).is_some_and(|a| a == "--dump") {
        match dump(args.get(2).map_or("BINANCE:BTCUSDT", |s| s), args.get(3).map_or("1h", |s| s)) {
            Ok(v) => println!("{v}"),
            Err(e) => {
                eprintln!("{e}");
                std::process::exit(1);
            }
        }
        return;
    }
    match args.get(1).map(String::as_str) {
        Some("--alerts") => return alerts::watch(),
        Some("--feed") => return feed::feed(&args[2..]),
        Some("--dump-hl") => match market::dump(&args[2], args.get(3).map_or("BTC", |s| s)) {
            Ok(v) => return println!("{v}"),
            Err(e) => { eprintln!("{e}"); std::process::exit(1) }
        },
        Some("--dump-sign") => return println!("{}", sign::dump()),
        Some("--wc-test") => return wc::test(args.get(2).map_or("", |s| s)),
        Some("--order-test") => return funds::order_test(),
        Some("--dump-foot") => return println!("{}", foot::dump(&args[2], &args[3], args.get(4).map_or("", |s| s))),
        Some("--symbols") => return feed::symbols(),
        _ => {}
    }
    // already open: that one shows the coin and comes to the front
    if !args.iter().any(|a| a == "--new") && single::hand_over(args.iter().find_map(|a| a.strip_prefix("--symbol=")).unwrap_or("")) {
        return;
    }
    let mut app = QGuiApplication::new();
    // the Wayland app id: matches hyperv-nativa.desktop
    QGuiApplication::set_desktop_file_name(&QString::from("hyperv-nativa"));
    let mut engine = QQmlApplicationEngine::new();
    if let Some(engine) = engine.as_mut() {
        engine.load(&QUrl::from("qrc:/qt/qml/HyperV/qml/Main.qml"));
    }
    if let Some(app) = app.as_mut() {
        app.exec();
    }
}
