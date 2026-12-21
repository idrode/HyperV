// The Hyperliquid sums against hyperV's own code, with the same real data:
//   target/release/hyperv-nativa --dump-hl http://SERVER:8787 BTC | node tests/compare-hl.mjs ~/velas-app
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
const app = process.argv[2];
const d = JSON.parse(readFileSync(0));
globalThis.localStorage = { getItem: () => '', setItem() {} };
globalThis.document = { visibilityState: 'visible' };
Date.now = () => d.now;
globalThis.fetch = async () => ({ ok: true, json: async () => d.snap });
const at = (f) => import(pathToFileURL(`${app}/app/hl/${f}`));
const { hl, parsePositions, WIN } = await at('store.js'), C = await at('calc.js');
await hl.pollCtx();
for (const [c, rows] of Object.entries(d.seeds)) hl.pairs.get(c).seed(rows);
hl.whales = d.states.map((s, i) => ({ addr: '' + i, value: 0, positions: parsePositions(s) }));
hl.extra = { coin: d.coin, interval: '1h', candles: d.candles, funding: d.funding };
let bad = 0, n = 0, worst = 0;
const same = (what, a, b, tol = 1e-9) => {
  n++;
  if (a == null && b == null) return;
  const e = a == null || b == null ? Infinity : Math.abs(a - b) / Math.max(1e-9, Math.abs(a), Math.abs(b));
  worst = Math.max(worst, e);
  if (e > tol) { bad++; if (bad < 15) console.log('DISTINTO', what, a, b); }
};
for (const q of d.out.pairs) {
  const p = hl.pairs.get(q.n);
  same(q.n + ' chg', q.chg, p.chg24); same(q.n + ' apr', q.apr, p.fundApr); same(q.n + ' prem', q.prem, p.premBps); same(q.n + ' oi', q.oi, p.oiNtl);
  same(q.n + ' d5', q.d5, p.oiPct(WIN.m5)); same(q.n + ' d1', q.d1, p.oiPct(WIN.h1)); same(q.n + ' x1', q.x1, p.pxPct(WIN.h1)); same(q.n + ' wl', q.wl, hl.whaleLong(q.n));
  same(q.n + ' u1', q.u1, p.oiUsd(WIN.h1)); same(q.n + ' u4', q.u4, p.oiUsd(WIN.h4)); same(q.n + ' u24', q.u24, p.oiUsd(WIN.d1)); same(q.n + ' p24', q.p24, p.oiPctSlow(WIN.d1));
}
const p = hl.pairs.get(d.coin);
const e = C.liqEstimate(d.candles, p.oiNtl, p.mid, hl.whaleLiqs(d.coin), 40, 0.15);
e.forEach((b, i) => ['px', 'long', 'short', 'whale'].forEach((k, j) => same(`est ${i} ${k}`, d.out.est[i][j], b[k])));
const f = hl.liqFuel(d.coin); same('fuel abajo', d.out.fuel[0], f[0]); same('fuel arriba', d.out.fuel[1], f[1]);
same('percentil', d.out.pctl, hl.fundingPctile(p));
const s = hl.score(d.coin); [s.bear, s.bull, s.avail].forEach((v, i) => same('score ' + i, d.out.score[i], v));
const den = C.liqDensity(d.bars);
if (den) { same('vivos', d.out.dens.alive, den.alive.length); same('anomalas', d.out.dens.odd, den.classified); C.topBins(den, p.mid, 12).forEach((b, i) => { same('nivel ' + i, d.out.dens.top[i][0], (b.low + b.high) / 2); same('cuenta ' + i, d.out.dens.top[i][1], b.count); }); }
same('liq largo', d.out.liq[0], C.liqPrice(100, 10, 40, true)); same('liq corto', d.out.liq[1], C.liqPrice(100, 10, 40, false));
console.log(`${n} valores, ${bad} distintos, error máximo ${worst.toExponential(1)}; velas con OI ${d.bars.length}, densidad ${den ? 'sí' : 'no'}`);
process.exit(bad ? 1 : 0);
