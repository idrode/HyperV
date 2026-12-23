# hyperV nativa

hyperV rehecha en Rust + QML (cxx-qt 0.8), que sustituye a la versión anterior en Electron. Los `tests/*.mjs` comparan contra aquella y necesitan su código (`~/velas-app`), que no está en este repositorio.

- `src/net.rs`: Binance spot y perpetuos, Hyperliquid: historial por HTTP y en vivo por WebSocket (un hilo cada uno).
  Futuros de Binance: `wss://fstream.binance.com/market/stream`; la ruta antigua `/stream` conecta y no manda nada.
- `src/calc.rs`: RSI Modificado, Liquidaciones (ΔOI) y su mapa de calor. Puro.
- `src/chart.rs`: `Chart`: velas, vista, gestos ya traducidos, y los triángulos que dibuja la GPU. Los textos van a QML en `scene` (JSON).
- `src/hub.rs`: `Hub`: lista con precios, buscador, ajustes en `~/.config/hyperv-nativa/state.json`.
- `cpp/meshitem.h`: pasa a la GPU lo que calculó Rust (triángulos, la imagen del mapa y las cifras del footprint).
- `src/ind.rs`: indicadores integrados (RSI 14 de Wilder, Bollinger, ADX con +DI/−DI) como `Ind`: líneas sobre el precio o en un panel. Los scripts dan lo mismo.
- `src/draw.rs`: dibujos del usuario (tendencia, rayo, recta, horizontal, vertical, rectángulo, Fibonacci). Puntos en (tiempo, precio), guardados por símbolo en `~/.config/hyperv-nativa/drawings.json`.
- `src/script.rs`: indicadores propios en Rhai (`indicator`, `input`, `plot`, `plot_hist`, `hline`, `scale`, `fill_between`; series `close`…, `sma ema rma wma stdev highest lowest rsi atr cross_over`…). Se guardan en los ajustes (`scripts`); editor en `qml/ScriptSheet.qml`.
- `src/icons.rs`, `cpp/roundicon.h`: logos de las monedas: Binance, si no Hyperliquid, redondeados a PNG en `~/.cache/hyperv-nativa/icons` (fichero vacío = no hay, se reintenta a los 30 días). Sin logo, la inicial.
- `src/foot.rs`: footprint (operaciones de Binance, o el servidor de OI en Hyperliquid).
- `src/market.rs`, `hlcalc.rs`, `views.rs`: `Market`: datos, cuentas y JSON de las vistas de Hyperliquid.
- `src/funds.rs`: `Funds`: cuenta, órdenes y traspasos. **Dinero real.** `sign.rs` firma, `wc.rs` es WalletConnect
  (abre el relé solo mientras empareja o pide una firma), `vault.rs` guarda secretos en `~/.local/share/hyperv-nativa` (0600).
- `src/alerts.rs`: avisos de precio; `--alerts` los vigila (lo arranca `Crypto.qml` de la shell si hay alguno pendiente).
- `qml/`: `Main`, `ChartPage` (gráfico y dedos), `ListPage`, `IndicatorSheet`, `MarketPage` (base de las vistas) y una página por vista.

## Compilar, probar, instalar

```sh
cargo build --release && cargo test
target/release/hyperv-nativa --dump BINANCE:BTCUSDT 1h | node tests/compare.mjs ~/velas-app   # contra el código de hyperV
target/release/hyperv-nativa --dump-hl | node tests/compare-hl.mjs ~/velas-app       # vistas de Hyperliquid
target/release/hyperv-nativa --dump-foot BINANCE:BTCUSDT 5m | node tests/compare-foot.mjs ~/velas-app
target/release/hyperv-nativa --dump-sign | node tests/compare-sign.mjs ~/velas-app   # firmas y órdenes, sin red
target/release/hyperv-nativa --order-test      # testnet con clave nueva: qué dirección lee en cada firma
stdbuf -oL target/release/hyperv-nativa --wc-test | node tests/wallet.mjs ~/velas-app   # empareja con una wallet de prueba
scp target/release/hyperv-nativa MOVIL:/tmp/     # y a ~/.local/bin (mismo Qt en los dos)
```

Sin dedo: `--symbol=HYPERLIQUID:HYPE --tf=1h --all --list --search=pepe --sheet --cross --bench`
(`--bench`: a los 8 s se mueve sola 6 s y escribe los fps; hace falta `QT_FORCE_STDERR_LOGGING=1`).

Capturas sin pantalla, con lo que dibuja la GPU: `QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=rhi QSG_RHI_BACKEND=opengl`
y `--new --shots=DIR --steps=chart,funds --every=4000 --size=558x1130 [--view= --ind= --foot= --tab=trade --usd=250]`,
con `XDG_CONFIG_HOME` y `XDG_DATA_HOME` propios para no tocar los ajustes ni las claves.

## Reglas de Fondos

- La clave de operar no puede retirar. Va cifrada con contraseña (scrypt + ChaCha20-Poly1305) y se cierra al salir de la vista
  más de 20 s o apagar la pantalla. La wallet firma autorizar, depositar, retirar y traspasar.
- Mainnet pide escribir CONFIRMO en cada orden que abre; cerrar y cancelar piden un segundo toque.
- Una orden se envía una sola vez: si se corta la red no se repite sola. Cerrar y SL/TP leen antes el tamaño real.
- No se abre con la autorización a menos de 5 días de caducar.

## Fases

1. Gráfico, lista, volumen, RSI Modificado, Liquidaciones. **Hecha (21-12-2026).**
2. Vistas de Hyperliquid, OI y delta del servidor, footprint. **Hecha.**
3. Widgets del escritorio, precio en la isla y avisos. **Hecha.** La parte QML está en la shell del móvil
   (`9SproARCH/rootfs/shell/{Crypto,CryptoWidget,WidgetSheet,Island,Notifs}.qml`).
   `--feed SÍMBOLO...` escribe precios en JSON, `--symbols` la lista de monedas. Una sola ventana
   (`src/single.rs`): abrir otra vez con `--symbol=X` cambia la moneda de la que ya está; `--new` lo evita.
4. Fondos: wallet y órdenes. **Escrita**; falta probarla con una cuenta de verdad, primero en testnet.

No habrá editor Pine: los indicadores propios se escriben en Rhai.
