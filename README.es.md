<p align="center"><img src="hyperv.png" width="128" alt="Icono de hyperV"></p>

# hyperV

<p align="center"><a href="README.md">English</a> · <b>Español</b></p>

Terminal de gráficos cripto **nativa, pensada para teléfonos con Linux en ARM**: Rust + QML (cxx-qt 0.8), sin navegador ni Electron, para manejarla con el dedo. Se desarrolla y se usa en un RedMagic 9S Pro con [Arch Linux ARM](https://github.com/idrode/9SproARCH).

- Gráficos de Binance (spot y perpetuos) y Hyperliquid en vivo.
- Volumen, RSI, Bollinger, ADX, CVDD de Bitcoin (on-chain), RSI Modificado, Liquidaciones, footprint, herramientas de dibujo e indicadores propios en Rhai.
- Vistas de Hyperliquid: ranking, mapas, flujo, ballenas y wallet.
- Fondos y órdenes en Hyperliquid por WalletConnect (**todavía sin probar con una cuenta real**).
- Avisos de precio.

## Capturas

<p align="center">
  <img src="capturas/grafico.png" width="260" alt="Gráfico de BTC con Bollinger, liquidaciones, volumen, RSI y ADX">
  <img src="capturas/mapa.png" width="260" alt="Mapa de Hyperliquid por funding anual">
  <img src="capturas/liquidaciones.png" width="260" alt="Liquidaciones estimadas de BTC y densidad por cambio de open interest">
  <img src="capturas/ballenas.png" width="260" alt="Ballenas: posiciones de las mayores cuentas de Hyperliquid">
  <img src="capturas/flujo.png" width="260" alt="Flujo: dinero que entra y sale por moneda">
</p>

## Datos de Hyperliquid y servidor propio

Los datos salen de las API públicas de Binance y Hyperliquid. Hyperliquid no guarda parte del pasado, así que algunas funciones usan un servidor propio que recopila datos de su API con [hl-oi-collector](https://github.com/idrode/hl-oi-collector):

- Indicadores de open interest y delta agresivo en el gráfico.
- Historial del footprint en Hyperliquid.
- Historial de ΔOI, flujo, densidad de liquidaciones y CVD en las vistas.

La dirección del servidor se pone en la vista Ranking. Sin él, la app funciona igual, pero esos datos faltan o solo se acumulan en vivo mientras está abierta.

## Código

- `src/net.rs`: Binance spot y perpetuos, Hyperliquid: historial por HTTP y en vivo por WebSocket (un hilo cada uno).
  Futuros de Binance: `wss://fstream.binance.com/market/stream`; la ruta antigua `/stream` conecta y no manda nada.
- `src/calc.rs`: RSI Modificado, Liquidaciones (ΔOI) y su mapa de calor. Puro.
- `src/chart.rs`: `Chart`: velas, vista, gestos ya traducidos, y los triángulos que dibuja la GPU. Los textos van a QML en `scene` (JSON).
- `src/hub.rs`: `Hub`: lista con precios, buscador, ajustes en `~/.config/hyperv-nativa/state.json`.
- `cpp/meshitem.h`: pasa a la GPU lo que calculó Rust (triángulos, la imagen del mapa y las cifras del footprint).
- `src/ind.rs`: indicadores integrados (RSI 14 de Wilder, Bollinger, ADX con +DI/−DI) como `Ind`: líneas sobre el precio o en un panel. Los scripts dan lo mismo.
- `src/draw.rs`: dibujos del usuario (tendencia, rayo, recta, horizontal, vertical, rectángulo, Fibonacci). Puntos en (tiempo, precio), guardados por símbolo en `~/.config/hyperv-nativa/drawings.json`.
- `src/onchain.rs`: CVDD diario de Bitcoin y su precio de antes de los exchanges (2010-2017), de [Bitview](https://bitview.space) (gratis, sin clave, datos CC BY 4.0). Se guarda en `~/.cache/hyperv-nativa/bitview.json`. En velas de 1d y 1w hay escala logarítmica (botón LOG), que se activa sola con el CVDD.
- `src/script.rs`: indicadores propios en Rhai (`indicator`, `input`, `plot`, `plot_hist`, `hline`, `scale`, `fill_between`; series `close`…, `sma ema rma wma stdev highest lowest rsi atr cross_over`…). Se guardan en los ajustes (`scripts`); editor en `qml/ScriptSheet.qml`.
- `src/icons.rs`, `cpp/roundicon.h`: logos de las monedas: Binance, si no Hyperliquid, redondeados a PNG en `~/.cache/hyperv-nativa/icons` (fichero vacío = no hay, se reintenta a los 30 días). Sin logo, la inicial.
- `src/foot.rs`: footprint (operaciones de Binance, o el servidor de OI en Hyperliquid).
- `src/market.rs`, `hlcalc.rs`, `views.rs`: `Market`: datos, cuentas y JSON de las vistas de Hyperliquid.
- `src/funds.rs`: `Funds`: cuenta, órdenes y traspasos. **Dinero real.** `sign.rs` firma, `wc.rs` es WalletConnect
  (abre el relé solo mientras empareja o pide una firma), `vault.rs` guarda secretos en `~/.local/share/hyperv-nativa` (0600).
- `src/alerts.rs`: avisos de precio; `--alerts` los vigila (lo arranca `Crypto.qml` de la shell si hay alguno pendiente).
- `qml/`: `Main`, `ChartPage` (gráfico y dedos), `ListPage`, `IndicatorSheet`, `MarketPage` (base de las vistas) y una página por vista. `CoinReel`: la moneda de la cabecera (toque: `CoinPanel`, buscador y favoritas; arrastrar arriba o abajo: la siguiente favorita).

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

## Licencia

[MIT](LICENSE).
