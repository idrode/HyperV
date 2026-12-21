// A wallet of test with a new key: hyperv-nativa --wc-test | node tests/wallet.mjs ~/velas-app
// Uses WalletConnect's own library, scans the URI, approves, signs the typed data it is asked and refuses personal_sign.
import { createRequire } from 'node:module';
import { createInterface } from 'node:readline';
import { pathToFileURL } from 'node:url';
const app = process.argv[2], req = createRequire(app + '/package.json');
const S = await import(pathToFileURL(app + '/app/hl/sign.js'));
const SignClient = req('@walletconnect/sign-client').default ?? req('@walletconnect/sign-client').SignClient;
const pk = S.newPrivateKey(), me = S.addressOf(pk), t0 = Date.now(), say = (...a) => console.log(((Date.now() - t0) / 1000).toFixed(1), ...a);
const c = await SignClient.init({ projectId: '35d44d49c2dee217a3eb24bb4410acc7', logger: 'silent', metadata: { name: 'Prueba', description: 'x', url: 'https://localhost', icons: [] } });
let hash = '';
c.on('session_proposal', async ({ id, params }) => {
  const ns = params.optionalNamespaces.eip155;
  say('propuesta de', params.proposer.metadata.name, ns.chains.join());
  await c.approve({ id, namespaces: { eip155: { accounts: ns.chains.map(x => x + ':' + me), methods: ns.methods, events: ns.events } } });
});
c.on('session_request', async ({ id, topic, params }) => {
  say('pide', params.request.method, params.chainId);
  if (params.request.method === 'personal_sign') return c.respond({ topic, response: { id, jsonrpc: '2.0', error: { code: 5000, message: 'User rejected.' } } });
  const h = S.typedDataHash(JSON.parse(params.request.params[1])), g = S.signHash(pk, h);
  hash = S.hex(h);
  await c.respond({ topic, response: { id, jsonrpc: '2.0', result: g.r + g.s.slice(2) + g.v.toString(16) } });
});
c.on('session_delete', () => say('sesión cerrada por la app'));
for await (const l of createInterface({ input: process.stdin })) {
  if (l.startsWith('URI ')) { say('escaneado'); await c.pair({ uri: l.slice(4) }); }
  else say(l, l.startsWith('HASH') ? '' : l.startsWith('SESION') ? (l.includes(me) ? '✓ misma cuenta' : 'OTRA CUENTA') : '');
  if (/^(FIN|ERROR)/.test(l)) { setTimeout(() => { say('hash firmado', hash); process.exit(0); }, 2500); }
}
