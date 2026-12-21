// hyperv-nativa --dump-foot SYMBOL TF [SERVER] | node tests/compare-foot.mjs ~/velas-app
// The levels, POC, value area and imbalances against hyperV's own functions,
// and the volume of each whole bar against the exchange's candle.
import { readFileSync } from 'node:fs';
const src = readFileSync(process.argv[2] + '/app/footprint.js', 'utf8');
const cut = (a, b) => src.slice(src.indexOf(a), src.indexOf(b));
const { barView, imbalances, stacks, MULTS, nice } = new Function(
  cut('const MULTS', 'const DEFAULTS') + cut('const nice', 'function socket') + cut('function barView', 'function isPartial') + cut('function imbalances', 'function createLayer') + 'return { barView, imbalances, stacks, MULTS, nice }')();
const d = JSON.parse(readFileSync(0, 'utf8'));
let n = 0, bad = 0;
const eq = (what, a, b) => { n++; if (JSON.stringify(a) !== JSON.stringify(b)) { if (bad++ < 5) console.log('DISTINTO', what, JSON.stringify(a).slice(0, 200), JSON.stringify(b).slice(0, 200)); } };
const near = (what, a, b) => { n++; if (Math.abs(a - b) > 1e-9 * Math.max(1, Math.abs(a))) { if (bad++ < 5) console.log('DISTINTO', what, a, b); } };
eq('mult', d.mult, MULTS.find(m => d.base * m >= d.target * 0.7) || 100);
let whole = 0, off = 0;
for (const r of d.recs) {
  const st = { base: d.base }, rec = { lv: new Map(r.lv), ver: 0 };
  const v = barView(st, rec, d.mult, 70), i = imbalances(v, 3);
  eq('niveles', r.levels.map(l => l[0]), v.levels.map(l => l[3]));
  r.levels.forEach((l, k) => { near('venta', l[1], v.levels[k][1]); near('compra', l[2], v.levels[k][2]); });
  for (const k of ['poc', 'vah', 'val']) eq(k, r[k], v[k]);
  for (const k of ['max', 'maxVol', 'maxD']) near(k, r[k], v[k]);
  const s = x => [...x].sort((a, b) => a - b);
  eq('compra x3', r.buy, s(i.buy)); eq('venta x3', r.sell, s(i.sell));
  eq('apilados', [r.stB, r.stS], [stacks(i.buy, 3), stacks(i.sell, 3)]);
  const b = d.bars.find(b => b.time === r.t), last = d.bars.at(-1).time;
  if (b && r.t < last && !r.partial) { whole++; if (Math.abs(r.v / b.vol - 1) > 0.002) { off++; if (off < 4) console.log('volumen', new Date(r.t).toISOString(), r.v, b.vol); } }
}
console.log(`${d.info}; ${d.recs.length} velas, ${n} valores, ${bad} distintos; volumen igual al de la bolsa en ${whole - off} de ${whole} velas enteras`);
