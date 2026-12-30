// What the paths of the solver ask for goes to the server, and its replies come back to them: apiclient-host --seed runs a loopback page, and
// the server compares what it was asked. The visit's requests are in the order of the page and each is there once, though the solver runs the same
// code. The page has a check on its address that this visit does not pass: the request behind it is sent, and what it asks for next has what the
// server said to that. A click that nobody makes loads a chunk, once and with the cookies, whose own request is composed.
//
//   node testing/solving_sends_native.mjs --host <apiclient-host>
"use strict";
import { createServer } from 'node:http';
import { hostArguments, hostSession, report } from './host_session.mjs';

const args = hostArguments('solving_sends_native.mjs', ['host']);

// One request after the other, so that their order is the page's.
const PAGE = `<!doctype html><title>sends</title><img src="/pixel.png"><script src="/app.js"></script>`;
const APP = `addEventListener('click', async () => { (await import('/chunk.js')).saves({ title: 'a' }); });
(async () => {
  const q = new URLSearchParams(location.search);
  document.cookie = 'seen=1';
  if (q.get('admin') === 'yes') await fetch('/forced/admin?by=' + q.get('by'), { method: 'POST', body: 'a=1' });
  const me = await (await fetch('/api/me', { headers: { 'X-App': 'sends' } })).json();
  if (q.get('plan') === 'pro') {
    const { token } = await (await fetch('/forced/plan')).json();
    await fetch('/forced/next?of=' + token);
    fetch('/forced/save?token=' + token, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ token }) });
  }
  if (location.hash === '#debug') navigator.sendBeacon('/forced/debug', 'x');
  if (window.name) new Image().src = '/forced/name?' + window.name;
  setTimeout(async () => {
    await fetch('/api/items', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ of: me.id, n: 1 }) });
    await fetch('/end');
  }, 700);
})();`;
const CHUNK = `export const saves = (of) => fetch('/forced/by-chunk', { method: 'POST', body: JSON.stringify(of) });`;
const VISIT = ['GET /', 'GET /pixel.png', 'GET /app.js', 'GET /api/me', 'POST /api/items', 'GET /end'];
const PIXEL = Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==', 'base64');

const asked = [];
const server = createServer(async (req, res) => {
  const at = Date.now();
  let body = '';
  for await (const chunk of req) body += chunk;
  asked.push({ what: `${req.method} ${req.url}`, at, cookie: req.headers.cookie ?? '', body });
  const [type, text] = { '/': ['text/html; charset=utf-8', PAGE], '/app.js': ['text/javascript', APP], '/chunk.js': ['text/javascript', CHUNK], '/pixel.png': ['image/png', PIXEL],
                         '/api/me': ['application/json', '{"id":7,"role":"user"}'], '/forced/plan': ['application/json', '{"token":"t9x"}'] }[req.url] ?? ['application/json', '{}'];
  res.writeHead(200, { 'Content-Type': type, 'Cache-Control': 'no-store', 'Set-Cookie': 'session=s1' });
  res.end(text);
});
await new Promise((r) => server.listen(0, '127.0.0.1', r));
const seed = `http://127.0.0.1:${server.address().port}/`;
const records = [], NEXT = 'GET /forced/next?of=t9x', composed = new Set(), OF_CHUNK = `POST ${seed}forced/by-chunk`;
const session = await hostSession(args, seed, {
  solves: true,
  done: () => ['GET /end', NEXT].every((what) => asked.some((r) => r.what === what)) && composed.has(OF_CHUNK),
  after: 15000,
  line: (name, record) => { if (name === '@RECORD' && /\/forced\//.test(record.address)) { composed.add(`${record.method} ${record.address}`); records.push(JSON.stringify(record)); } },
});
server.close();

const ICON = 'GET /favicon.ico', LOADED = 'GET /chunk.js', chunks = asked.filter((r) => r.what === LOADED), visits = asked.filter((r) => r.what !== LOADED && !/ \/forced\//.test(r.what));
const all = visits.map((r) => r.what), what = all.filter((r) => r !== ICON), of = (name) => asked.find((r) => r.what === name);
const item = of('POST /api/items'), me = of('GET /api/me'), waited = item && me ? item.at - me.at : 0;
report([
  ['control: the solver composed what the visit does not send', composed.size > 0, [...composed].join('; ') || 'nothing'],
  ['the server was asked what the page does on a visit, in order, for its icon once, and nothing twice', JSON.stringify(what) === JSON.stringify(VISIT) && all.length === VISIT.length + 1, all.join(', ')],
  ['each request carries the cookie of the answers before it', visits.slice(1).every((r) => /\bsession=s1\b/.test(r.cookie)), visits.map((r) => r.cookie || '-').join(', ')],
  ['a path that the visit does not take had the reply of the server to go on with', of(NEXT) !== undefined, asked.filter((r) => /plan|next/.test(r.what)).map((r) => r.what).join(', ')],
  ['what it would post holds that too, and never came', records.some((of) => /POST/.test(of) && /save/.test(of) && /t9x/.test(of)) && !asked.some((r) => r.what.includes('/save')), records.filter((of) => of.includes('save')).join('; ')],
  ['no request of such a path came that changes something', !asked.some((r) => r.what.startsWith('POST /forced/')), ''],
  ['and asked for that once', asked.filter((r) => r.what === 'GET /forced/plan').length === 1, ''],
  ['the script that a click loads was fetched once, with the cookies', chunks.length === 1 && /\bsession=s1\b/.test(chunks[0].cookie), chunks.map((r) => r.cookie || 'none').join(', ') || 'not fetched'],
  ['and what that asks for is composed', composed.has(OF_CHUNK), [...composed].join('; ')],
  ['a body holds what the reply before it said', item?.body === '{"of":7,"n":1}', item?.body],
  ['a request behind a timer leaves no sooner than its time', waited >= 700, `${waited} ms`],
], session);
