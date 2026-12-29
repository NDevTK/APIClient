// A page's requests are those of the path that a visit takes, and by default no other path's but the scripts that it loads: apiclient-host
// --seed runs a loopback page, and the server compares what it was asked, request by request in order, with the list of what the page does
// on a visit. The page has checks on its address, on a cookie and on a reply that this visit does not pass, each with a request behind it, so
// other paths have something to send; the control is that the solver composed those requests. A click that nobody makes loads a chunk, which
// is fetched without cookies and whose own request is listed and not sent.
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
                         '/api/me': ['application/json', '{"id":7,"role":"user"}'] }[req.url] ?? ['application/json', '{}'];
  res.writeHead(200, { 'Content-Type': type, 'Cache-Control': 'no-store', 'Set-Cookie': 'session=s1' });
  res.end(text);
});
await new Promise((r) => server.listen(0, '127.0.0.1', r));
const seed = `http://127.0.0.1:${server.address().port}/`;
const composed = new Set(), OF_CHUNK = `POST ${seed}forced/by-chunk`;
const session = await hostSession(args, seed, {
  done: () => asked.some((r) => r.what === 'GET /end') && composed.has(OF_CHUNK),
  after: 15000,
  line: (name, record) => { if (name === '@RECORD' && /\/forced\//.test(record.address)) composed.add(`${record.method} ${record.address}`); },
});
server.close();

const ICON = 'GET /favicon.ico', LOADED = 'GET /chunk.js', chunks = asked.filter((r) => r.what === LOADED), visits = asked.filter((r) => r.what !== LOADED);
const all = visits.map((r) => r.what), what = all.filter((r) => r !== ICON), of = (name) => asked.find((r) => r.what === name);
const item = of('POST /api/items'), me = of('GET /api/me'), waited = item && me ? item.at - me.at : 0;
report([
  ['control: the solver composed what the visit does not send', composed.size > 0, [...composed].join('; ') || 'nothing'],
  ['the server was asked what the page does on a visit, in order, for its icon once, and nothing else', JSON.stringify(what) === JSON.stringify(VISIT) && all.length === VISIT.length + 1, all.join(', ')],
  ['each request carries the cookie of the answers before it', visits.slice(1).every((r) => /\bsession=s1\b/.test(r.cookie)), visits.map((r) => r.cookie || '-').join(', ')],
  ['the script that a click loads was fetched once, without cookies', chunks.length === 1 && chunks[0].cookie === '', chunks.map((r) => r.cookie || 'none').join(', ') || 'not fetched'],
  ['and what that asks for is listed, and was not sent', composed.has(OF_CHUNK) && !all.some((r) => r.includes('by-chunk')), [...composed].join('; ')],
  ['a body holds what the reply before it said', item?.body === '{"of":7,"n":1}', item?.body],
  ['a request behind a timer leaves no sooner than its time', waited >= 700, `${waited} ms`],
], session);
