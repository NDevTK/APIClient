// The person closes the window while the page's server never answers: apiclient-host --scripted-window opens a page that asks
// seven addresses, six of which take every connection HTTP/1.1 keeps to a host. The rows are Chrome 159.0.8154.112's: a beacon
// sent before the close, or as the page hides, is written once the close has given the connections up; the seventh request
// never leaves; and the process waits for no answer. A second session on the profile asks the seventh again.
//
//   node testing/quit_requests_native.mjs --host <apiclient-host> --engine <qjs.cwasm> [--log <file>]
"use strict";
import { spawn } from 'node:child_process';
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';

const args = {};
for (let i = 2; i < process.argv.length; i += 2) args[process.argv[i].replace(/^--/, '')] = process.argv[i + 1];
if (!args.host || !args.engine) {
  console.log('usage: node testing/quit_requests_native.mjs --host <apiclient-host> --engine <qjs.cwasm> [--log <file>]');
  process.exit(2);
}

// The stated time from the close to the process's end: what the page's end, the keepalive requests and the parks take.
const WITHIN = 20000;
let answers = false;
const said = [];
const page = `<!doctype html><title>quit</title><style>body{margin:0}button{width:600px;height:300px}</style>
<button onclick="navigator.sendBeacon('/before')">press</button><script>
for (let i = 1; i <= HELD; i++) fetch('/held' + i).then((r) => r.text(), String).then((t) => navigator.sendBeacon('/got/' + i + '/' + t));
addEventListener('pagehide', () => navigator.sendBeacon('/hides'));</script>`;
const server = createServer((req, res) => {
  const { pathname } = new URL(req.url, 'http://x');
  if (pathname !== '/favicon.ico' && !pathname.startsWith('/page')) said.push(pathname);
  if (pathname.startsWith('/page')) {
    res.writeHead(200, { 'Content-Type': 'text/html' });
    return res.end(page.replace('HELD', pathname.slice(5)));
  }
  if (!pathname.startsWith('/held') || answers) return res.end('ok');
});
await new Promise((r) => server.listen(0, '127.0.0.1', r));

const dir = mkdtempSync(join(tmpdir(), 'quit-requests-'));
const net = join(dirname(args.host), 'apiclient-net-process' + (process.platform === 'win32' ? '.exe' : ''));
const bypass = '127.0.0.1,localhost', nap = (ms) => new Promise((r) => setTimeout(r, ms));
let log = '';
const rows = [];
// One session on `profile`: opened, `met` awaited, `acts` made, and closed. What the server was told, and how it ended.
const session = async (profile, held, met, acts) => {
  said.length = 0;
  let err = '', gone = null;
  const host = spawn(args.host, ['--engine', args.engine, '--net-process', net, '--user-data-dir', join(dir, profile),
                                 '--scripted-window', '-', '--seed', `http://127.0.0.1:${server.address().port}/page${held}`],
                     { stdio: ['pipe', 'ignore', 'pipe'], env: { ...process.env, NO_PROXY: bypass, no_proxy: bypass } });
  host.stderr.on('data', (d) => { err += d; });
  const ended = new Promise((r) => host.on('close', (c, sig) => r(gone = sig || String(c))));
  for (const end = Date.now() + 60000; !(met() && err.includes('@SHOWN')) && gone === null && Date.now() < end;) await nap(50);
  await nap(500);
  const before = [...said];
  const closed = Date.now();
  if (gone === null) host.stdin.write([...acts, 'close', ''].join('\n'));
  const stop = setTimeout(() => host.kill('SIGKILL'), 120000);
  const code = await ended;
  clearTimeout(stop);
  log += err;
  const lost = err.split('\n').filter((l) => l.includes('@INSTANCEGONE') || l.includes('@E ')).map((l) => l.slice(0, 300));
  // What the zone answered an engine for the held addresses, the person's page and the solving run alike.
  const paid = [...err.matchAll(/^\[host\] @PAID (.*)$/gm)].map((m) => JSON.parse(m[1])).filter((p) => p.url.includes('/held'))
    .map((p) => p.verdict);
  return { before, after: said.slice(before.length), took: Date.now() - closed, code, lost, paid };
};
const held = () => said.filter((p) => p.startsWith('/held')).length;
const row = (what, ok, detail) => rows.push([what, ok, detail]);
const ends = (what, s) => {
  row(`${what}: the process ends within ${WITHIN / 1000} s with status 0, no instance lost`,
      s.code === '0' && s.took <= WITHIN && s.lost.length === 0, `${s.took} ms, status ${s.code} ${s.lost.join(' ')}`);
};
const PRESS = ['move 200 300', 'press', 'release'];

let s = await session('free', 0, () => true, PRESS);
row('with connections free: the beacon before the close and the one as the page hides leave',
    s.after.join(' ') === '/before /hides', s.after.join(' ') || 'nothing');
ends('with connections free', s);
s = await session('held', 7, () => held() === 6, PRESS);
row('six of seven requests are on the wire', s.before.join(' ').replace(/[1-6]/g, 'n') === Array(6).fill('/heldn').join(' '), s.before.join(' '));
row('with every connection held: the beacon before the close leaves', s.after.includes('/before'), s.after.join(' ') || 'nothing');
row('with every connection held: the seventh request does not', !s.after.some((p) => p.startsWith('/held')), s.after.join(' ') || 'nothing');
row('no engine is told an answer to any of the seven', s.paid.length === 0, s.paid.join(' ') || 'none');
ends('with every connection held', s);
answers = true;
s = await session('held', 7, () => said.filter((p) => p.startsWith('/got')).length === 7, []);
const got = said.filter((p) => p.startsWith('/got/')).sort().join(' ');
row('the next session asks all seven and is answered', new Set(s.before.filter((p) => p.startsWith('/held'))).size === 7 &&
    got === [1, 2, 3, 4, 5, 6, 7].map((i) => `/got/${i}/ok`).join(' '), got);
row('no request of the closed session is read as refused or failed', s.paid.length > 0 && s.paid.every((v) => v === 'response'), s.paid.join(' '));
ends('the next session', s);
server.closeAllConnections();
server.close();
if (args.log) writeFileSync(args.log, log);
rmSync(dir, { recursive: true, force: true });
for (const [what, ok, detail] of rows) console.log(`  ${ok ? 'PASS' : 'FAIL'} ${what} (${detail})`);
process.exit(rows.every((r) => r[1]) ? 0 : 1);
