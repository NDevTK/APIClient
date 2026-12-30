// A person sends a request whose token the server takes once: it is in the head and in the body of the reply to another request, which comes in
// pieces. They send that one again, have the page make theirs again, and the server takes it.
//
//   node testing/window_renews_native.mjs --host <apiclient-host> [--picture <file>]
"use strict";
import { randomBytes } from 'node:crypto';
import { createServer } from 'node:http';
import { hostArguments } from './host_session.mjs';
import { BLUE, nap, panelWindow, until } from './panel_window.mjs';
import { TOP, type } from './window_places.mjs';

const args = hostArguments('window_renews_native.mjs', ['host'], ' [--picture <file>]');
const PAGE = `<!doctype html><title>Till</title><h1>Till</h1><script>
window.till = { pay: async () => {
  const reply = await fetch('/api/once'), { key } = await reply.json();
  return fetch('/api/pay', { method: 'POST', headers: { 'content-type': 'application/json', 'x-key': key, 'x-nonce': reply.headers.get('x-nonce') || 'none' }, body: JSON.stringify({ amount: 7 }) });
} };
</script>`;
const heard = [];
let last = null, asked = 0;
const server = createServer((req, res) => {
  const answer = (status, of, more = {}) => { res.writeHead(status, { 'content-type': 'application/json', ...more }); res.end(JSON.stringify(of)); };
  req.resume().on('end', () => {
    if (req.url === '/') { res.writeHead(200, { 'content-type': 'text/html' }); return res.end(PAGE); }
    if (req.url === '/api/once') {
      asked++;
      last = { key: randomBytes(8).toString('hex'), nonce: randomBytes(8).toString('hex') };
      return answer(200, { key: last.key }, { 'x-nonce': last.nonce });
    }
    if (req.url !== '/api/pay') return answer(404, {});
    const wrong = ['key', 'nonce'].filter((of) => req.headers[`x-${of}`] !== last?.[of]);
    heard.push({ wrong });
    return answer(wrong.length ? 403 : 200, { wrong });
  });
});
await new Promise((r) => server.listen(0, '127.0.0.1', r));
const { put, click, isBare, first, text, close } = panelWindow(args.host, `http://127.0.0.1:${server.address().port}/`);
const rows = [];
const holds = (name, is, said = '') => { rows.push(!!is); console.log(`  ${is ? 'PASS' : 'FAIL'} ${name}${is ? '' : ` (${said || 'it does not'})`}`); };
let shot = 0;
const shows = async (what) => { if (args.picture) { put(`picture ${args.picture}.${++shot}-${what}.ppm`); await nap(400); } };
holds('the solver has the request that the page did not make', await until(() => /@RECORD [^\n]*\/api\/pay/.test(text()), 60000));
await until(async () => !await isBare([780, TOP + 10, 1000, TOP + 32]));
click([890, TOP + 20]);
await nap(2500);
await shows('list');
click([950, TOP + 66]);
put(...type('/api/pay'));
await nap(1500);
const button = [762, TOP + 100, 1384, TOP + 145];
/** The form of the one request that the filter leaves. */
const opens = async () => {
  click([950, TOP + 151]);
  await nap(1500);
  const send = await first(BLUE, 20, button);
  if (send) click(send);
  await nap(1500);
};
/** Sends what the form has, over the window's question. */
const sends = async (at) => {
  if (!at) return false;
  click(at);
  const confirms = await first(BLUE, 40, [200, 300, 1200, 800]);
  // What is pressed as the question comes up is not meant for it.
  await nap(1500);
  if (confirms) click(confirms);
  return !!confirms;
};
await opens();
await shows('form');
/* "has values of": the request to whose reply it owes them. */
const before = asked;
click([965, 410]);
await nap(1500);
await sends(await first(BLUE, 20, button));
holds('the request for the token is sent again', await until(() => asked > before));
await nap(1500);
await shows('renewed');
/* "make that one with it": the request that waits for this reply. */
click([975, 500]);
await nap(3000);
await shows('composed');
await sends(await first(BLUE, 20, button));
const says = await until(() => heard[0]);
holds('the server takes the token that the page made the request with', says && !says.wrong.length, JSON.stringify(says));
await shows('sent');
const crash = await close();
server.close(); server.closeAllConnections();
if (crash) console.log(`  FAIL ${crash}`);
console.log(`${rows.filter(Boolean).length} of ${rows.length} hold`);
process.exit(rows.every(Boolean) && !crash ? 0 : 1);
