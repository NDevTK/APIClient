// What two documents of one origin share of an image, against real Chrome's: one is plain, and the other has a policy that lets less load, of
// embedding, of its images' addresses behind a redirect, or none that matters to them, or both are plain and the answer says no-store. Each pair asks for one address, one document after the other
// and both at once, in either order. What is there is there for both, and what is under way is each one's own, so that what one may not have
// neither fails in the other nor comes by it. Chrome loads the page headed from a fresh profile, then apiclient-host --seed on the same port.
//
//   node testing/wire_images_native.mjs --chrome <binary> --host <apiclient-host>
"use strict";
import { createServer } from 'node:http';
import { launchChrome } from './chrome_launch.mjs';
import { hostArguments, hostSession, report } from './host_session.mjs';

const args = hostArguments('wire_images_native.mjs', ['chrome', 'host']);
const POLICIES = {
  plain: {},
  embeds: { 'Cross-Origin-Embedder-Policy': 'require-corp' },
  bare: { 'Cross-Origin-Embedder-Policy': 'credentialless' },
  own: { 'Content-Security-Policy': "img-src 'self'" },
  quiet: { 'Referrer-Policy': 'no-referrer' },
  other: {},
};
const PAGE = `<!doctype html><body><script>
const next = (count) => new Promise((r) => { const all = []; addEventListener('message', function hears({ data }) { if (all.push(data) === count) { removeEventListener('message', hears); r(all.sort().join(', ')); } }); });
const frame = async (name) => { const of = document.createElement('iframe'), is = next(1); of.src = 'frame/' + name; document.body.append(of); await is; return of; };
const load = (address, ...frames) => { const all = next(frames.length); frames.forEach((of) => of.contentWindow.postMessage(address, '*')); return all; };
(async () => {
  const said = [];
  for (const name of ${JSON.stringify(Object.keys(POLICIES).slice(1))}) for (const order of [['plain', name], [name, 'plain']]) {
    const address = (name === 'own' ? 'http://127.0.0.1:PORT/to/' : 'http://localhost:PORT/') + order.join('-'), [a, b] = [await frame(order[0]), await frame(order[1])];
    const by = [await load(address, a), await load(address, b)].join(', '), [c, d] = [await frame(order[0]), await frame(order[1])];
    said.push([order.join(' then '), by], [order.join(' with '), await load(address + '-both', c, d)]);
  }
  fetch('said', { method: 'POST', body: JSON.stringify(said) });
})();
</script>`;
const FRAME = (name) => `<!doctype html><script>addEventListener('message', ({ data }) => { const image = new Image(), says = (how) => () => parent.postMessage('${name} ' + how, '*'); image.onload = says('has it'); image.onerror = says('fails'); image.src = data; }); parent.postMessage('there', '*');</script>`;
const PIXEL = Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==', 'base64');

let said = null;
// How often each image was asked for whose answer is not to be kept.
const sent = new Map();
function counted([name, by]) {
  const count = sent.get(name.replace(/ (with|then) /, '-') + (name.includes(' with ') ? '-both' : ''));
  return [name, count === undefined ? by : `${by}, by ${count} requests`];
}
const server = createServer((req, res) => {
  const { pathname } = new URL(req.url, 'http://x'), port = server.address().port, [, first, second] = pathname.split('/');
  const gives = (type, body, more = {}) => { res.writeHead(200, { 'Content-Type': type, ...more }); res.end(body); };
  if (first === 'said') { let body = ''; req.on('data', (d) => { body += d; }); return req.on('end', () => { said = JSON.parse(body).map(counted); sent.clear(); res.end(); }); }
  if (first === 'favicon.ico') { res.writeHead(404); return res.end(); }
  if (first === '') return gives('text/html', PAGE.replaceAll('PORT', port), { 'Cache-Control': 'no-store' });
  if (first === 'frame') return gives('text/html', FRAME(second), POLICIES[second]);
  if (first === 'to') { res.writeHead(302, { Location: `http://localhost:${port}/${second}`, 'Cache-Control': 'max-age=600' }); return res.end(); }
  // Both have asked before it comes.
  if (first.includes('other')) sent.set(first, (sent.get(first) ?? 0) + 1);
  return setTimeout(() => gives('image/png', PIXEL, { 'Cache-Control': first.includes('other') ? 'private, no-store' : 'max-age=600' }), 50);
});
await new Promise((r) => server.listen(0, '127.0.0.1', r));
const seed = `http://127.0.0.1:${server.address().port}/`;
const c = launchChrome(args.chrome, seed, ['--no-proxy-server']);
for (const until = Date.now() + 30000; !said && Date.now() < until;) await new Promise((r) => setTimeout(r, 100));
const chrome = said ?? [];
await c.stop();
said = null;
const last = await hostSession(args, seed, { done: () => said !== null, ms: 40000 });
const host = new Map(said ?? []);
server.close();
server.closeAllConnections();

const rows = [['Chrome came to the end', chrome.length > 0, `${chrome.length} pairs`]];
for (const [name, want] of chrome) rows.push([name, host.get(name) === want, host.get(name) === want ? want : `Chrome: ${want}; host: ${host.get(name)}`]);
report(rows, last);
