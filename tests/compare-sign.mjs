// hyperv-nativa --dump-sign | node tests/compare-sign.mjs ~/velas-app
// The actions against hyperV's trade.js (with a false l1 that only notes them) and the signatures against its sign.js.
import { readFileSync, writeFileSync, rmSync } from 'node:fs';
import { createRequire } from 'node:module';
import { pathToFileURL } from 'node:url';
const app = process.argv[2], d = JSON.parse(readFileSync(0, 'utf8'));
const S = await import(pathToFileURL(app + '/app/hl/sign.js'));
let n = 0, bad = 0;
const eq = (what, a, b) => { n++; if (JSON.stringify(a) !== JSON.stringify(b)) { bad++; console.log('DISTINTO', what, JSON.stringify(a), JSON.stringify(b)); } };
eq('dirección', d.address, S.addressOf(d.key));
for (const x of d.l1) eq('firma ' + x.action.type, x.sig, S.signL1Action(d.key, x.action, null, x.nonce, x.main));
for (const x of d.user) {
  const kind = { approveAgent: 'ApproveAgent', withdraw3: 'Withdraw', usdClassTransfer: 'UsdClassTransfer' }[x.action.type];
  const td = S.userTypedData('HyperliquidTransaction:' + kind, x.action);
  eq('typed ' + kind, x.typed, td); eq('hash ' + kind, x.hash, S.hex(S.typedDataHash(td)));
}
for (const [v, dec, px, sz, w] of d.px) { eq('px', px, S.roundPx(v, dec)); eq('sz', sz, S.roundSz(v, dec)); eq('texto', w, S.floatToWire(px)); }
// trade.js with its imports changed
let src = readFileSync(app + '/app/hl/trade.js', 'utf8').replace(/^import .*$/gm, '').replace(/export /g, '');
const acts = [], l1 = async (_, a) => { acts.push(a); return { response: { data: { statuses: [{ filled: { totalSz: '0.01235', avgPx: '1' } }] } } }; };
const T = new Function('l1', 'floatToWire', 'roundPx', 'roundSz', 'statusText', src + '; return { openPosition, closePosition, cancelOrder, setTriggers }')(l1, S.floatToWire, S.roundPx, S.roundSz, () => '');
const btc = { name: 'BTC', asset: 0, szDec: 5, maxLev: 40 }, pepe = { name: 'kPEPE', asset: 137, szDec: 0, maxLev: 10 }, no = () => {};
await T.openPosition('x', btc, { isBuy: true, lev: 5, cross: true, sz: 0.0123456, mid: 44851.5, sl: 43000.4, tp: 48000 }, no);
await T.openPosition('x', pepe, { isBuy: false, lev: 3, cross: false, sz: 41234.4, mid: 0.0026104, limitPx: 0.00271239 }, no);
await T.closePosition('x', btc, -0.01235, 44851.5); await T.closePosition('x', pepe, 41234, 0.0026104);
await T.cancelOrder('x', btc, 123456789012); await T.setTriggers('x', pepe, -41234, [], null, 0.002);
acts.forEach((a, i) => eq('acción ' + i, d.l1[i * 2].action, a));
console.log(`${n} comprobaciones, ${bad} distintas (${acts.length} acciones)`);
