// The HTTP/2 `cookie` fields against real Chrome's: one loopback HTTP/2 server, its certificate made for this
// run, serves a page whose response sets three cookies and whose script fetches `/g`, then `/end`. Chrome loads
// it from a fresh profile (certificate errors ignored), then apiclient-host --seed loads it, on the same port
// and trusting that certificate, and `/g`'s cookie fields (each field named `cookie`, in order, and the field
// before the first) are compared: RFC 9113 §8.2.3 lets a client send one field per cookie-pair.
//
//   (`--log <file>` writes the host's stderr there)
//   node testing/cookie_h2_native.mjs --chrome <binary> --host <apiclient-host> --engine <qjs.wasm>
//                                     --store <object store>
"use strict";
import { spawn, spawnSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { createSecureServer } from 'node:http2';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';

const args = {};
for (let i = 2; i < process.argv.length; i += 2) args[process.argv[i].replace(/^--/, '')] = process.argv[i + 1];
if (!args.chrome || !args.host || !args.engine || !args.store) {
  console.log('usage: node testing/cookie_h2_native.mjs --chrome <binary> --host <apiclient-host> --engine <qjs.wasm> ' +
              '--store <object store>');
  process.exit(2);
}

const certs = mkdtempSync(join(tmpdir(), 'cookie-h2-cert-'));
const made = spawnSync('openssl', ['req', '-x509', '-newkey', 'rsa:2048', '-nodes', '-keyout', join(certs, 'key.pem'),
                                   '-out', join(certs, 'cert.pem'), '-days', '1', '-subj', '/CN=localhost',
                                   '-addext', 'subjectAltName=DNS:localhost'], { stdio: 'ignore' });
if (made.status !== 0) { console.log('  FAIL openssl could not make the server certificate'); process.exit(1); }

let run = null;
const server = createSecureServer({ key: readFileSync(join(certs, 'key.pem')), cert: readFileSync(join(certs, 'cert.pem')) },
                                  (req, res) => {
  if (run && req.url !== '/favicon.ico') run.push([`${req.method} ${req.url}`, req.rawHeaders]);
  if (req.url === '/') {
    res.writeHead(200, { 'content-type': 'text/html', 'cache-control': 'no-store',
                         'set-cookie': ['a=1; Path=/', 'b=2; Path=/', 'c=3; Path=/'] });
    res.end('<script>fetch("/g").then(function () { return fetch("/end"); });</script>');
  } else {
    res.writeHead(200, { 'cache-control': 'no-store' });
    res.end('x');
  }
});
await new Promise((r) => server.listen(0, '127.0.0.1', r));
const seed = `https://localhost:${server.address().port}/`;
const ended = () => run.some(([k]) => k === 'GET /end');

const chrome = [];
run = chrome;
{
  const profile = mkdtempSync(join(tmpdir(), 'cookie-h2-'));
  const c = spawn(args.chrome, ['--headless=new', '--no-sandbox', '--no-first-run', '--ignore-certificate-errors',
                                `--user-data-dir=${profile}`, seed], { stdio: 'ignore' });
  const until = Date.now() + 30000;
  while (!ended() && Date.now() < until) await new Promise((r) => setTimeout(r, 200));
  c.kill();
  await new Promise((r) => c.on('close', r));
  rmSync(profile, { recursive: true, force: true, maxRetries: 20, retryDelay: 500 });
}
const host = [];
run = host;
let err = '', code;
{
  // The host's profile, fresh for this case (testing/README.md).
  const userData = mkdtempSync(join(tmpdir(), 'cookie-h2-host-'));
  const h = spawn(args.host, ['--engine', args.engine, '--net-process', join(dirname(args.host), 'apiclient-net-process'),
                              '--additional-trust-anchors', join(certs, 'cert.pem'), '--store', args.store, '--user-data-dir', userData, '--seed', seed],
                  { stdio: ['ignore', 'pipe', 'pipe'], env: { ...process.env, NO_PROXY: 'localhost', no_proxy: 'localhost' } });
  h.stdout.resume();
  h.stderr.on('data', (d) => { err += d; });
  code = await new Promise((r) => h.on('close', (c, sig) => r(sig || c)));
  rmSync(userData, { recursive: true, force: true });
}
server.close();
rmSync(certs, { recursive: true, force: true });
if (args.log) writeFileSync(args.log, err);

const cookies = (raw) => {
  const out = [];
  let before = null;
  for (let i = 0; i < raw.length; i += 2) {
    if (raw[i] === 'cookie') { if (before === null) before = raw[i - 2]; out.push(raw[i + 1]); }
  }
  return { before, out };
};
const want = chrome.find(([k]) => k === 'GET /g'), got = host.find(([k]) => k === 'GET /g');
const w = want ? cookies(want[1]) : null, g = got ? cookies(got[1]) : null;
const rows = [
  ['Chrome sent /g with cookies', w !== null && w.out.length > 0, w ? JSON.stringify(w) : 'Chrome never sent it'],
  ["the host's /g cookie fields are Chrome's", w !== null && g !== null && JSON.stringify(w) === JSON.stringify(g),
   g ? `host ${JSON.stringify(g)}` : 'the host never sent it'],
];
for (const [what, ok, detail] of rows) console.log(`  ${ok ? 'PASS' : 'FAIL'} ${what} (${detail})`);
console.log(`  host ended ${code}; its last line: ${err.trim().split('\n').pop()}`);
process.exit(rows.every((r) => r[1]) ? 0 : 1);
