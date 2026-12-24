// Solving a page sends nothing: apiclient-host --seed runs a loopback page twice, once with its renderer process, which solves the
// page, and once with testing/native/idle_renderer.rs in that one's place, which takes the page and does nothing. The server
// compares what it was asked, request by request in order, with every header as it was sent and every body, and with the list of what
// the page does on a visit. The page has checks on its address, on a cookie and on a reply that this visit does not pass, each
// with a request behind it, so the solver has something to send; the control is that it composed those requests.
//
//   node testing/solving_sends_native.mjs --host <apiclient-host> --idle <idle_renderer> --engine <qjs.cwasm>
"use strict";
import { copyFileSync, linkSync, mkdtempSync, rmSync } from 'node:fs';
import { createServer } from 'node:http';
import { dirname, join } from 'node:path';
import { hostArguments, hostSession, report } from './host_session.mjs';

const args = hostArguments('solving_sends_native.mjs', ['host', 'idle']);

// One request after the other, so that their order is the page's.
const PAGE = `<!doctype html><title>sends</title><img src="/pixel.png"><script src="/app.js"></script>`;
const APP = `(async () => {
  const q = new URLSearchParams(location.search);
  document.cookie = 'seen=1';
  if (q.get('admin') === 'yes') await fetch('/forced/admin?by=' + q.get('by'), { method: 'POST', body: 'a=1' });
  const me = await (await fetch('/api/me', { headers: { 'X-App': 'sends' } })).json();
  if (location.hash === '#debug') navigator.sendBeacon('/forced/debug', 'x');
  if (window.name) new Image().src = '/forced/name?' + window.name;
  await fetch('/api/items', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ of: me.id, n: 1 }) });
  await fetch('/end');
})();`;
const VISIT = ['GET /', 'GET /pixel.png', 'GET /app.js', 'GET /api/me', 'POST /api/items', 'GET /end'];
const PIXEL = Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==', 'base64');

let asked = [];
const server = createServer(async (req, res) => {
  let body = '';
  for await (const chunk of req) body += chunk;
  asked.push({ what: `${req.method} ${req.url}`, headers: req.rawHeaders.join('\n'), body });
  const [type, text] = { '/': ['text/html; charset=utf-8', PAGE], '/app.js': ['text/javascript', APP], '/pixel.png': ['image/png', PIXEL],
                         '/api/me': ['application/json', '{"id":7,"role":"user"}'] }[req.url] ?? ['application/json', '{}'];
  res.writeHead(200, { 'Content-Type': type, 'Cache-Control': 'no-store', 'Set-Cookie': 'session=s1' });
  res.end(text);
});
await new Promise((r) => server.listen(0, '127.0.0.1', r));
const seed = `http://127.0.0.1:${server.address().port}/`;

const ends = process.platform === 'win32' ? '.exe' : '';
// Beside the host, where the profile that lets it make a sandbox covers what it is.
const dir = mkdtempSync(join(dirname(args.host), 'solving-sends-'));
const beside = (name, from) => {
  try { linkSync(from, join(dir, name)); } catch { copyFileSync(from, join(dir, name)); }
};
beside('apiclient-host' + ends, args.host);
beside('apiclient-net-process' + ends, join(dirname(args.host), 'apiclient-net-process' + ends));
beside('apiclient-renderer-process' + ends, args.idle);

async function run(host) {
  asked = [];
  const session = await hostSession({ ...args, host }, seed, { done: () => asked.some((r) => r.what === 'GET /end'), after: 15000 });
  const composed = [...session.text.matchAll(/^\[host\] @RECORD (.*)$/gm)].map((m) => JSON.parse(m[1]))
    .filter((r) => /\/forced\//.test(r.address)).map((r) => `${r.method} ${r.address}`);
  return { session, asked, composed: [...new Set(composed)], solved: /@SOLVING .*"solved":true/.test(session.text) };
}
const solving = await run(args.host), idle = await run(join(dir, 'apiclient-host' + ends));
server.close();
rmSync(dir, { recursive: true, force: true });

// Where two runs part, for a person to read.
const parts = () => {
  for (let i = 0; i < Math.max(solving.asked.length, idle.asked.length); i++) {
    const [a, b] = [solving.asked[i], idle.asked[i]];
    if (JSON.stringify(a) !== JSON.stringify(b)) return `request ${i + 1}: ${JSON.stringify(a)} and ${JSON.stringify(b)}`;
  }
  return `${solving.asked.length} requests`;
};
const what = (r) => r.asked.map((q) => q.what);
report([
  ['the page was given to a solver', solving.solved && idle.solved, `${solving.solved}, ${idle.solved}`],
  ['control: the solver composed what the visit did not send', solving.composed.length > 0, solving.composed.join('; ') || 'nothing'],
  ['control: the idle one composed nothing', idle.composed.length === 0, idle.composed.join('; ') || 'nothing'],
  ['the server was asked the same, header by header, in the same order', JSON.stringify(solving.asked) === JSON.stringify(idle.asked), parts()],
  ['and nothing but what the page does on a visit', JSON.stringify(what(solving)) === JSON.stringify(VISIT), what(solving).join(', ')],
  ['the idle run ended as well', idle.session.code === '0', `status ${idle.session.code}`],
], solving.session);
