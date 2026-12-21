// Our indicators against hyperV's own code, on the same bars:
//   target/release/hyperv-nativa --dump BINANCE:BTCUSDT 1h | node tests/compare.mjs ~/velas-app
import fs from 'node:fs';
const app = process.argv[2], d = JSON.parse(fs.readFileSync(0));
const cut = (f, a, b) => { const s = fs.readFileSync(`${app}/app/${f}`, 'utf8'); return s.slice(s.indexOf(a), s.indexOf(b)).replaceAll('export ', ''); };
const rsi = new Function(cut('rsi-modificado.js', 'const SOURCES', 'class RsiMod') + 'return computeRsiMod')()(d.bars);
const liq = new Function(cut('liquidations.js', 'const LEVS', 'async function getJSON') + 'return computeLiquidations')()(d.bars, d.oi);
let dif = 0, n = 0;
rsi.forEach((v, i) => { if ((v == null) !== (d.rsi[i] == null)) throw Error('hueco en ' + i); if (v != null) { n++; dif = Math.max(dif, Math.abs(v - d.rsi[i])); } });
if (liq.levels.length !== d.levels.length) throw Error(`niveles: ${liq.levels.length} y ${d.levels.length}`);
let rel = 0;
liq.levels.forEach((l, k) => { const [i, end, y, usd] = d.levels[k]; if (l.i !== i || l.end !== end) throw Error('nivel ' + k); rel = Math.max(rel, Math.abs(l.y / y - 1), Math.abs(l.usd / usd - 1)); });
console.log(`RSI: ${n} velas, dif. máx. ${dif.toExponential(1)}; liquidaciones: ${liq.levels.length} niveles iguales (vivos ${liq.levels.filter(l => l.alive).length}), dif. relativa máx. ${rel.toExponential(1)}`);
