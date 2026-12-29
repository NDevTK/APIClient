// How many connections a page's requests are made over against real Chrome's, on loopback servers: twenty-seven requests to three hosts
// over HTTP/1.1; and eight at once to a host over HTTP/2, twice, whose server lets its session go between them, so that the second time
// finds a host that is known to speak it. Chrome loads each headed from a fresh profile, then apiclient-host --seed on the same port.
//
//   node testing/connections_native.mjs --chrome <binary> --host <apiclient-host>
"use strict";
import { spawnSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { createServer } from 'node:http';
import { createSecureServer } from 'node:http2';
import { createServer as listener } from 'node:net';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { launchChrome } from './chrome_launch.mjs';
import { hostArguments, hostSession, report } from './host_session.mjs';

const args = hostArguments('connections_native.mjs', ['chrome', 'host']);
const HEAD = { 'content-type': 'text/html', 'cache-control': 'no-store', 'access-control-allow-origin': '*' };
const get = `const get = (host, count) => Promise.allSettled(Array.from({ length: count }, (_, i) =>
  fetch(location.protocol + "//" + host + ":" + location.port + "/" + i, { cache: "no-store" })));`;
const pages = {
  http: `<!doctype html><script>${get}
Promise.all(["a.test", "b.test", "c.test"].map(h => get(h, 9))).then(() => fetch("/end"));</script>`,
  https: `<!doctype html><script>${get}
(async () => { await get("a.test", 8); await fetch("/closes"); await new Promise(r => setTimeout(r, 500)); await get("a.test", 8); fetch("/end"); })();</script>`,
};

let run = null;
const counts = (host) => run.counts[host] ??= { now: 0, most: 0, sockets: new Set() };
const first = createServer((req, res) => {
  if (req.url === '/end') run.over = true;
  const of = counts(req.headers.host.split(':')[0]);
  of.sockets.add(req.socket);
  of.most = Math.max(of.most, ++of.now);
  setTimeout(() => { of.now--; res.writeHead(200, HEAD); res.end(req.url === '/' ? pages.http : 'x'); }, 200);
});

const certs = mkdtempSync(join(tmpdir(), 'connections-cert-'));
const cert = join(certs, 'cert.pem'), key = join(certs, 'key.pem');
const made = spawnSync('openssl', ['req', '-x509', '-newkey', 'rsa:2048', '-nodes', '-keyout', key, '-out', cert, '-days', '1',
                                   '-subj', '/CN=localhost', '-addext', 'subjectAltName=DNS:localhost,DNS:a.test'], { stdio: 'ignore' });
if (made.status !== 0) { console.log('  FAIL openssl could not make the server certificate'); process.exit(1); }
const second = createSecureServer({ key: readFileSync(key), cert: readFileSync(cert) }, (req, res) => {
  if (req.url === '/end') run.over = true;
  if (req.url === '/closes') {
    run.phase = 'again';
    run.sessions.forEach((of) => of.close());
  }
  res.writeHead(200, HEAD);
  setTimeout(() => res.end(req.url === '/' ? pages.https : 'x'), 50);
});
second.on('session', (session) => { if (session.socket.servername === 'a.test') run.sessions.push(session); });
second.on('sessionError', () => {});
second.on('tlsClientError', () => {});
// Each connection to a.test counts by its first bytes, and its handshake is answered late, so none stands before the last one began. One that begins once
// another was answered does not count: as the first session stands, the others are closed, and in 4 of 30 runs Chrome 159 made a connection in such a
// place for a request that had not heard of the session yet. Both pools have that rule (ProcessPendingRequest), whose race is Chrome's threads'.
const behind = listener((socket) => socket.once('readable', () => {
  const hello = socket.read();
  if (hello === null) return;
  socket.unshift(hello);
  const of = run, phase = of.phase ?? 'at first', isOne = hello.includes('a.test');
  if (isOne && !of.answered.has(phase)) counts(phase).sockets.add(socket);
  setTimeout(() => { if (isOne) of.answered.add(phase); second.emit('connection', socket); }, 100);
}));

const rows = [];
let last = null;
for (const [server, scheme, forChrome, forHost] of [
  [first, 'http', [], []],
  [behind, 'https', ['--ignore-certificate-errors'], ['--additional-trust-anchors', cert]],
]) {
  await new Promise((r) => server.listen(0, '127.0.0.1', r));
  const seed = `${scheme}://localhost:${server.address().port}/`;
  const ended = () => run.over === true;
  const begins = () => { run = { counts: {}, sessions: [], answered: new Set() }; return run; };
  const chrome = begins();
  const c = launchChrome(args.chrome, seed, ['--no-proxy-server', '--host-resolver-rules=MAP * 127.0.0.1', ...forChrome]);
  const until = Date.now() + 30000;
  while (!ended() && Date.now() < until) await new Promise((r) => setTimeout(r, 200));
  await c.stop();
  const host = begins();
  last = await hostSession(args, seed, { done: ended, ms: 30000, extra: forHost });
  server.close();
  rows.push([`${scheme}: Chrome reached the page's end`, chrome.over === true, '']);
  for (const name of Object.keys(chrome.counts)) {
    const [want, got] = [chrome, host].map((of) => of.counts[name] ?? { sockets: new Set() });
    // Whether Chrome asks for the page's icon while the connection of the page is still busy is a race.
    const isRace = name === 'localhost';
    rows.push([`${scheme}, ${name}: as many connections as Chrome`, (isRace || want.sockets.size === got.sockets.size) && want.most === got.most,
               `Chrome ${want.sockets.size} with ${want.most} requests at once, host ${got.sockets.size} with ${got.most}`]);
  }
}
rmSync(certs, { recursive: true, force: true });
report(rows, last);
