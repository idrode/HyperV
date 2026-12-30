<p align="center"><img src="hyperv.png" width="128" alt="hyperV icon"></p>

# hyperV

<p align="center"><b>English</b> · <a href="README.es.md">Español</a></p>

A **native crypto charting terminal built for ARM Linux phones**: Rust + QML (cxx-qt 0.8), no browser and no Electron, made to be used with your fingers. It is developed and used on a RedMagic 9S Pro running [Arch Linux ARM](https://github.com/idrode/9SproARCH).

The app's interface is in Spanish.

- Live charts from Binance (spot and perpetuals) and Hyperliquid.
- Volume, RSI, Bollinger, ADX, Bitcoin's CVDD (on-chain), Modified RSI, Liquidations, footprint, drawing tools and your own indicators written in Rhai.
- Hyperliquid views: ranking, maps, flow, whales and wallet.
- Funds and orders on Hyperliquid through WalletConnect (**not yet tested with a real account**).
- Price alerts.

## Screenshots

<p align="center">
  <img src="capturas/grafico.png" width="260" alt="BTC chart with Bollinger bands, liquidations, volume, RSI and ADX">
  <img src="capturas/mapa.png" width="260" alt="Hyperliquid map by annualised funding">
  <img src="capturas/liquidaciones.png" width="260" alt="Estimated BTC liquidations and density by open interest change">
  <img src="capturas/ballenas.png" width="260" alt="Whales: positions of the largest Hyperliquid accounts">
  <img src="capturas/flujo.png" width="260" alt="Flow: money moving in and out of each coin">
</p>

## Hyperliquid data and your own server

The data comes from the public Binance and Hyperliquid APIs. Hyperliquid does not keep part of the past, so some features use your own server, which collects data from its API with [hl-oi-collector](https://github.com/idrode/hl-oi-collector):

- Open interest and aggressive delta indicators on the chart.
- Footprint history on Hyperliquid.
- History of ΔOI, flow, liquidation density and CVD in the views.

The server address is set in the Ranking view. Without it the app still works, but that data is missing or only builds up live while the app is open.

## Code

- `src/net.rs`: Binance spot and perpetuals, Hyperliquid: history over HTTP and live data over WebSocket (one thread each).
  Binance futures: `wss://fstream.binance.com/market/stream`; the old `/stream` path connects but sends nothing.
- `src/calc.rs`: Modified RSI, Liquidations (ΔOI) and their heatmap. Pure functions.
- `src/chart.rs`: `Chart`: candles, viewport, already translated gestures, and the triangles the GPU draws. Text goes to QML in `scene` (JSON).
- `src/hub.rs`: `Hub`: price list, search, settings in `~/.config/hyperv-nativa/state.json`.
- `cpp/meshitem.h`: hands the GPU what Rust computed (triangles, the heatmap image and the footprint figures).
- `src/ind.rs`: built-in indicators (Wilder's RSI 14, Bollinger, ADX with +DI/−DI) as `Ind`: lines over the price or in a panel. Scripts return the same type.
- `src/draw.rs`: user drawings (trend line, ray, extended line, horizontal, vertical, rectangle, Fibonacci). Points are (time, price), saved per symbol in `~/.config/hyperv-nativa/drawings.json`.
- `src/onchain.rs`: Bitcoin's daily CVDD and its price from before the exchanges (2010-2017), from [Bitview](https://bitview.space) (free, no key, data under CC BY 4.0). Kept in `~/.cache/hyperv-nativa/bitview.json`. 1d and 1w bars have a logarithmic scale (LOG button), on by itself with CVDD.
- `src/script.rs`: your own indicators in Rhai (`indicator`, `input`, `plot`, `plot_hist`, `hline`, `scale`, `fill_between`; series `close`…, `sma ema rma wma stdev highest lowest rsi atr cross_over`…). Saved in the settings (`scripts`); editor in `qml/ScriptSheet.qml`.
- `src/icons.rs`, `cpp/roundicon.h`: coin logos: from Binance, otherwise Hyperliquid, rounded to PNG in `~/.cache/hyperv-nativa/icons` (empty file = no logo, retried after 30 days). Without a logo, the initial is shown.
- `src/foot.rs`: footprint (Binance trades, or the OI server on Hyperliquid).
- `src/market.rs`, `hlcalc.rs`, `views.rs`: `Market`: data, calculations and JSON for the Hyperliquid views.
- `src/funds.rs`: `Funds`: account, orders and transfers. **Real money.** `sign.rs` signs, `wc.rs` is WalletConnect
  (opens the relay only while pairing or requesting a signature), `vault.rs` keeps secrets in `~/.local/share/hyperv-nativa` (0600).
- `src/alerts.rs`: price alerts; `--alerts` watches them (started by the shell's `Crypto.qml` if any is pending).
- `qml/`: `Main`, `ChartPage` (chart and touch), `ListPage`, `IndicatorSheet`, `MarketPage` (base of the views) and one page per view. `CoinReel`: the coin in the header (tap: `CoinPanel`, search and favourites; drag up or down: next favourite).

## Build, test, install

```sh
cargo build --release && cargo test
target/release/hyperv-nativa --dump BINANCE:BTCUSDT 1h | node tests/compare.mjs ~/velas-app   # against the hyperV code
target/release/hyperv-nativa --dump-hl | node tests/compare-hl.mjs ~/velas-app       # Hyperliquid views
target/release/hyperv-nativa --dump-foot BINANCE:BTCUSDT 5m | node tests/compare-foot.mjs ~/velas-app
target/release/hyperv-nativa --dump-sign | node tests/compare-sign.mjs ~/velas-app   # signatures and orders, offline
target/release/hyperv-nativa --order-test      # testnet with a new key: which address each signature resolves to
stdbuf -oL target/release/hyperv-nativa --wc-test | node tests/wallet.mjs ~/velas-app   # pairs with a test wallet
scp target/release/hyperv-nativa PHONE:/tmp/     # then into ~/.local/bin (same Qt on both)
```

This version replaces an earlier one written in Electron. The `tests/*.mjs` scripts compare against it and need its code (`~/velas-app`), which is not in this repository.

Without touching the screen: `--symbol=HYPERLIQUID:HYPE --tf=1h --all --list --search=pepe --sheet --cross --bench`
(`--bench`: after 8 s it scrolls by itself for 6 s and prints the fps; needs `QT_FORCE_STDERR_LOGGING=1`).

Headless screenshots of what the GPU draws: `QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=rhi QSG_RHI_BACKEND=opengl`
and `--new --shots=DIR --steps=chart,funds --every=4000 --size=558x1130 [--view= --ind= --foot= --tab=trade --usd=250]`,
with their own `XDG_CONFIG_HOME` and `XDG_DATA_HOME` so your settings and keys are not touched.

## Funds rules

- The trading key cannot withdraw. It is stored encrypted with a password (scrypt + ChaCha20-Poly1305) and locks after you leave the view
  for more than 20 s or turn the screen off. The wallet signs authorising, depositing, withdrawing and transferring.
- Mainnet requires typing CONFIRMO for every order that opens a position; closing and cancelling require a second tap.
- An order is sent only once: if the network drops it is not resent. Close and SL/TP read the real size first.
- No position is opened when the authorisation expires in less than 5 days.

## Phases

1. Chart, list, volume, Modified RSI, Liquidations. **Done (2026-12-21).**
2. Hyperliquid views, server OI and delta, footprint. **Done.**
3. Desktop widgets, price in the island and alerts. **Done.** The QML side lives in the phone's shell
   ([9SproARCH](https://github.com/idrode/9SproARCH), `rootfs/shell/{Crypto,CryptoWidget,WidgetSheet,Island,Notifs}.qml`).
   `--feed SYMBOL...` writes prices as JSON, `--symbols` the coin list. Single window
   (`src/single.rs`): opening again with `--symbol=X` switches the coin of the running one; `--new` skips that.
4. Funds: wallet and orders. **Written**; still to be tested with a real account, on testnet first.

There will be no Pine editor: your own indicators are written in Rhai.

## License

[MIT](LICENSE).
