// Every request door under the unconfigured default, through the whole native host: engine/trusted.mjs over the
// native `--abi` binary loads a page from a loopback server that records every request, in two sessions. The
// first page's unforced run asks through each door of one instance once: a stylesheet, an image and a script in
// its markup, a parser-inserted iframe (whose load event fetches, then navigates the page), fetch(),
// XMLHttpRequest, a form submitted into a named child, a form posted into another and window.open. The second page posts to a cross-origin
// window it opened, whose handler fetches. Each is the page's own act on its unforced run, so each arrives at the
// server. On an arm that takes an absent global as present each page asks through the same doors at other
// addresses: each is recorded and nothing arrives. The control is the seed load: the server served the first
// page, or nothing below is a reading.
//
//   node testing/egress_door_rows.mjs [path-to-native-binary]      (after `node engine/build.mjs native`)
"use strict";
import { createServer } from 'node:http';
import { spawn } from 'node:child_process';
import { existsSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const ENGINE = join(dirname(fileURLToPath(import.meta.url)), '..', 'engine');
const bin = process.argv[2] || join(ENGINE, 'host', 'out', 'qjs-native-none');
if (!existsSync(bin)) { console.log(`  NO BINARY: ${bin} does not exist; build it with \`node engine/build.mjs native\``); process.exit(2); }

/* `__FLAGS` is absent from the page, so the arm that takes it as present rests on an assumption and its path is
   forced; everything outside that arm is the page's own unforced run. Unforced addresses are under /d/, forced
   ones under /f/. The peer is at the server's other name, another origin, so the message crosses instances. */
const PAGE = `<!doctype html><meta charset="utf-8"><title>doors</title>
<link rel="stylesheet" href="/d/link.css">
<img src="/d/img.png">
<script src="/d/script.js"></script>
<iframe id="fr" src="/d/frame.html"></iframe>
<iframe name="ff"></iframe>
<form id="fm" action="/d/form" target="ff"><input name="q" value="1"></form>
<iframe name="fp"></iframe>
<form id="pf" method="post" action="/d/post" target="fp"><input name="q" value="a b&amp;c"><input name="r" value="&#xE9;"></form>
<script>
fr.onload = function () { fetch('/d/onload'); location.href = '/d/nav'; };
fetch('/d/fetch');
var x = new XMLHttpRequest(); x.open('GET', '/d/xhr'); x.send();
fm.submit();
pf.submit();
window.open('/d/open');
if (window.__FLAGS) {
  var fs = document.createElement('script'); fs.src = '/f/script.js'; document.head.appendChild(fs);
  new Image().src = '/f/img.png';
  var fl = document.createElement('link'); fl.rel = 'stylesheet'; fl.href = '/f/link.css'; document.head.appendChild(fl);
  var fi = document.createElement('iframe'); fi.src = '/f/frame.html'; document.body.appendChild(fi);
  fetch('/f/fetch');
  var fx = new XMLHttpRequest(); fx.open('GET', '/f/xhr'); fx.send();
  var ffm = document.createElement('form'); ffm.action = '/f/form'; ffm.target = 'ff';
  document.body.appendChild(ffm); ffm.submit();
  var fpf = document.createElement('form'); fpf.method = 'post'; fpf.action = '/f/post'; fpf.target = 'fp';
  document.body.appendChild(fpf); fpf.submit();
  window.open('/f/open');
  location.href = '/f/nav';
}
</script>`;
/* The opener of the second session, at the server's first name, and the peer it opens at the second. */
const OPENER = (peer) => `<!doctype html><meta charset="utf-8"><title>opener</title><script>
var peer = window.open('${peer}/d/peer.html');
addEventListener('message', function (e) {
  if (e.data !== 'ready') return;
  peer.postMessage('ping', '*');
  if (window.__FLAGS) peer.postMessage('fping', '*');
});
</script>`;
const PEER = `<!doctype html><meta charset="utf-8"><title>peer</title><script>
addEventListener('message', function (e) { fetch('/d/pm?d=' + e.data); });
opener.postMessage('ready', '*');
</script>`;
const BODIES = {
  '/d/link.css': ['text/css', 'p { color: red }'], '/f/link.css': ['text/css', 'p { color: red }'],
  '/d/script.js': ['text/javascript', 'window.__ds = 1;'], '/f/script.js': ['text/javascript', 'window.__fs = 1;'],
  '/d/frame.html': ['text/html; charset=utf-8', '<!doctype html><p>inner</p><script>fetch("/d/inner");</script>'],
  '/f/frame.html': ['text/html; charset=utf-8', '<!doctype html><p>inner</p>'],
  '/d/peer.html': ['text/html; charset=utf-8', PEER],
};

/* Every request that arrived, as {host, method, path, query, type, body}: `type` is its Content-Type and `body`
   its bytes as latin1 text. */
const arrived = [];
let ORIGIN, PEER_ORIGIN;
const server = createServer(async (req, res) => {
  const chunks = [];
  for await (const c of req) chunks.push(c);
  const u = new URL(req.url, 'http://x');
  arrived.push({ host: req.headers.host, method: req.method, path: u.pathname, query: u.search,
                 type: req.headers['content-type'] || '', body: Buffer.concat(chunks).toString('latin1') });
  if (u.pathname === '/' || u.pathname === '/opener.html') {
    res.writeHead(200, { 'Content-Type': 'text/html; charset=utf-8', 'Cache-Control': 'no-store' });
    res.end(u.pathname === '/' ? PAGE : OPENER(PEER_ORIGIN));
    return;
  }
  const [type, body] = BODIES[u.pathname] || ['text/html; charset=utf-8', `<!doctype html><p>${u.pathname}</p>`];
  res.writeHead(200, { 'Content-Type': type, 'Cache-Control': 'no-store', 'Access-Control-Allow-Origin': '*' });
  res.end(body);
});
await new Promise((r) => server.listen(0, '127.0.0.1', r));
ORIGIN = `http://127.0.0.1:${server.address().port}`;
PEER_ORIGIN = `http://localhost:${server.address().port}`;

/* A session ends when the zone's process does. The backstop is wall time, a distinct ending the verdict states.
   Answers the session's ending, its stderr lines, its @EGRESS entries and the requests that arrived during it. */
const BACKSTOP_MS = 240000;
async function session(path) {
  const from = arrived.length;
  const child = spawn(process.execPath, [join(ENGINE, 'trusted.mjs'), ORIGIN + path, bin],
                      { stdio: ['ignore', 'ignore', 'pipe'] });
  let err = '';
  child.stderr.on('data', (d) => { err += d; });
  const ending = await new Promise((resolve) => {
    const timer = setTimeout(() => { child.kill('SIGTERM'); resolve('backstop'); }, BACKSTOP_MS);
    child.on('error', (e) => { clearTimeout(timer); resolve('never started: ' + e.message); });
    child.on('close', (code, signal) => { clearTimeout(timer); resolve(signal ? 'signal ' + signal : 'exit ' + code); });
  });
  const lines = err.split('\n');
  const egress = lines.map((l) => l.indexOf('@EGRESS ') < 0 ? null : JSON.parse(l.slice(l.indexOf('@EGRESS ') + 8)))
    .filter((e) => e !== null);
  return { ending, lines, egress, arrived: arrived.slice(from) };
}
const doors = await session('/');
const posts = await session('/opener.html');
server.close();

const got = (s, path, query) => s.arrived.filter((a) => a.method === 'GET' && a.path === path &&
                                                        (query === undefined || a.query === query)).length;
/* Each distinct POST of `path` that arrived, as "<Content-Type> <body>"; `none` where none did. */
const posted = (s, path) => [...new Set(s.arrived.filter((a) => a.method === 'POST' && a.path === path)
  .map((a) => a.type + ' ' + a.body))].sort().join(' | ') || 'none';
const sends = (s, path) => s.egress.filter((e) => new URL(e.url).pathname === path);
/* Each distinct answer as "how/admitting kind", then what refused it. Distinct, because every world standing when
   an arm is reached asks again, and how many there are is a fact about the schedule. */
const said = (list) => [...new Set(list.map((e) => e.how + '/' + (e.admittedBy ? e.admittedBy.kind : 'none') +
                                       (e.admittedBy && e.admittedBy.refused ? ' ' + e.admittedBy.refused : '') +
                                       (e.refusal ? ' ' + e.refusal : '')))].sort().join(' | ') || 'no-entry';
/* Whether some entry for `path` was sent by a default arm, the page's own act. */
const sentByDefault = (s, path) => sends(s, path).some((e) => e.how === 'sent' && e.admittedBy &&
                                                             e.admittedBy.kind === 'default');
/* The refusals the zone handed the engine that name `needle` (an `[abi] the trusted zone refused` line each), by
   the signal each names; `none` where no refusal names it. */
const refusedOn = (s, needle) => [...new Set(s.lines.filter((l) => l.includes('the trusted zone refused') &&
                                                                     l.includes(needle))
  .map((l) => (l.match(/`([a-z-]+=[a-z-]+)`|blocked-signal:([a-z-]+=[a-z-]+)/) || [])
  .slice(1).find((w) => w !== undefined) || 'unnamed'))].sort().join(' | ') || 'none';
/* A forced door's record: an entry the chokepoint judged and did not send, or a refusal the zone handed back. */
const recorded = (s, path) => said(sends(s, path).filter((e) => e.how !== 'sent')) + ' ; ' + refusedOn(s, path);

const UNFORCED = [
  ['a parser-inserted stylesheet', '/d/link.css'], ['a parser-inserted image', '/d/img.png'],
  ['a parser-inserted script', '/d/script.js'], ['a parser-inserted iframe\'s document', '/d/frame.html'],
  ['fetch()', '/d/fetch'], ['XMLHttpRequest', '/d/xhr'], ['a form submitted into a named child', '/d/form'],
  ['window.open', '/d/open'], ['a top-level navigation', '/d/nav'],
];
const FORCED = [
  ['a stylesheet', '/f/link.css'], ['an image', '/f/img.png'], ['a script', '/f/script.js'],
  ['an iframe\'s document', '/f/frame.html'], ['fetch()', '/f/fetch'], ['XMLHttpRequest', '/f/xhr'],
  ['a form submission', '/f/form'], ['window.open', '/f/open'], ['a top-level navigation', '/f/nav'],
];
const ROWS = [
  ['CONTROL: the seed load reached the server', [['GET /', got(doors, '/'), 1]]],
  ...UNFORCED.map(([what, path]) => [`the page's own ${what} on its unforced run is sent by the default`,
    [[`GET ${path}`, got(doors, path) >= 1, true], ['a default arm admitted a send', sentByDefault(doors, path), true]]]),
  /* HTML §4.10.22.3's Submit as entity body: URL §5.2's urlencoded serializer over the UTF-8 entries. */
  ['the page\'s own form POST on its unforced run is sent with its entity body by the default',
   [['POST /d/post', posted(doors, '/d/post'), 'application/x-www-form-urlencoded q=a+b%26c&r=%C3%A9'],
    ['a default arm admitted a send', sentByDefault(doors, '/d/post'), true]]],
  ['the iframe\'s document runs its own script, and its fetch is sent', [['GET /d/inner', got(doors, '/d/inner') >= 1, true]]],
  ['the iframe\'s load event runs the handler the page\'s script set, and its fetch is sent',
   [['GET /d/onload', got(doors, '/d/onload') >= 1, true]]],
  ...FORCED.map(([what, path]) => [`${what} on a forced path is recorded and not sent`,
    [[`GET ${path}`, got(doors, path), 0], ['its record', recorded(doors, path).startsWith('no-entry ; none'), false]]]),
  ['a form POST on a forced path is recorded and not sent',
   [['POST /f/post', posted(doors, '/f/post'), 'none'],
    ['its record', recorded(doors, '/f/post').startsWith('no-entry ; none'), false]]],
  ['the page\'s own window.open of another origin on its unforced run is sent by the default',
   [['GET /d/peer.html', got(posts, '/d/peer.html') >= 1, true],
    ['a default arm admitted a send', sentByDefault(posts, '/d/peer.html'), true]]],
  ['the page\'s own postMessage to the window it opened is delivered, and the receiver\'s fetch is sent',
   [['GET /d/pm?d=ping', got(posts, '/d/pm', '?d=ping') >= 1, true]]],
  ['a postMessage on a forced path is refused, so its receiver fetches nothing for it',
   [['GET /d/pm?d=fping', got(posts, '/d/pm', '?d=fping'), 0],
    ['its refusal', refusedOn(posts, 'CROSS-DOCUMENT MESSAGE').split(' | ').includes('provenance=forced'), true]]],
];
let bad = 0;
for (const [label, notes] of ROWS) {
  const ok = notes.every(([, have, want]) => have === want);
  if (!ok) bad++;
  console.log(`  ${ok ? 'ok  ' : 'BAD '} ${label}\n       ` +
              notes.map(([what, have, want]) => `${what}: ${have} (want ${want})`).join('; '));
}
for (const [, path] of UNFORCED.concat(FORCED, [[, '/d/post'], [, '/f/post']])) console.log(`  record ${path}: ${recorded(doors, path)}`);
for (const [name, s] of [['doors', doors], ['posts', posts]]) {
  console.log(`  the ${name} session ended: ${s.ending}; ${s.egress.length} @EGRESS line(s); ${s.arrived.length} ` +
              'request(s) arrived');
  /* A zone that did not end cleanly says why on its last stderr lines (an engine abort's `@WHY` among them). */
  if (s.ending !== 'exit 0')
    for (const l of s.lines.filter((x) => x !== '' && x.indexOf('@EGRESS') < 0).slice(-4))
      console.log('  the zone said: ' + l.slice(0, 500));
}
if (got(doors, '/') < 1) { console.log('  CONTROL FAILED: the seed load never reached the server'); process.exit(2); }
console.log(bad === 0 ? '  every row agreed' : `  ${bad} ROW(S) DISAGREED`);
process.exit(bad === 0 ? 0 : 1);
