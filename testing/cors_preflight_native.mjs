// Fetch §4.8 CORS-preflight fetch and §4.9 CORS-preflight cache, as apiclient-host --seed runs a loopback page:
// a `fetch()` PUT with an `X-A` header from http://127.0.0.1:<port> to http://localhost:<port>, which is
// cross-origin. The rows: the preflight is an OPTIONS carrying Access-Control-Request-Method and -Headers and no
// cookie; the PUT follows it; a second identical PUT is answered by the preflight cache (no second OPTIONS); a
// PUT with a header the preflight did not grant sends a new preflight that the server refuses, and the PUT never
// leaves. With `--chrome`, real Chrome loads the same page from a fresh profile, the oracle the rows are read
// against.
//
//   (`--log <file>` writes the host's or Chrome's stderr there)
//   node testing/cors_preflight_native.mjs --host <apiclient-host> --engine <qjs.wasm> --store <object store>
//   node testing/cors_preflight_native.mjs --chrome <binary>
"use strict";
import { spawn } from 'node:child_process';
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';

const args = {};
for (let i = 2; i < process.argv.length; i += 2) args[process.argv[i].replace(/^--/, '')] = process.argv[i + 1];
if (!args.chrome && (!args.host || !args.engine || !args.store)) {
  console.log('usage: node testing/cors_preflight_native.mjs --host <apiclient-host> --engine <qjs.wasm> ' +
              '--store <object store> | --chrome <binary>');
  process.exit(2);
}

const sends = [];
let port = 0;
const page = () => '<!doctype html><html><head><title>preflight</title></head><body><script>' +
  `var x = "http://localhost:${port}/x";` +
  'function put(h) { return fetch(x, { method: "PUT", headers: h, body: "b" }).then(function (r) { return r.text(); },' +
  '  function () { return "error"; }); }' +
  'put({ "X-A": "1" }).then(function (a) { return put({ "X-A": "2" }).then(function (b) {' +
  '  return put({ "X-B": "3" }).then(function (c) { return fetch("/done?" + a + "," + b + "," + c); }); }); });' +
  '</script></body></html>';
const server = createServer((req, res) => {
  const u = new URL(req.url, 'http://x');
  if (u.pathname === '/favicon.ico') { res.writeHead(404); res.end(); return; }
  sends.push({ method: req.method, path: u.pathname + u.search, headers: req.rawHeaders });
  if (u.pathname === '/') {
    res.writeHead(200, { 'Content-Type': 'text/html; charset=utf-8', 'Cache-Control': 'no-store' });
    res.end(page());
  } else if (req.method === 'OPTIONS') {
    const asked = req.headers['access-control-request-headers'] || '';
    const head = { 'Access-Control-Allow-Origin': `http://127.0.0.1:${port}`, 'Access-Control-Max-Age': '600' };
    if (asked === 'x-a') Object.assign(head, { 'Access-Control-Allow-Methods': 'PUT', 'Access-Control-Allow-Headers': 'X-A' });
    res.writeHead(204, head);
    res.end();
  } else if (u.pathname === '/x') {
    res.writeHead(200, { 'Content-Type': 'text/plain', 'Access-Control-Allow-Origin': `http://127.0.0.1:${port}`,
                         'Cache-Control': 'no-store' });
    res.end('ok' + req.headers['x-a']);
  } else {
    res.writeHead(204, { 'Cache-Control': 'no-store' });
    res.end();
  }
});
await new Promise((r) => server.listen(0, '127.0.0.1', r));
port = server.address().port;
const seed = `http://127.0.0.1:${port}/`;
const done = () => sends.some((s) => s.path.startsWith('/done?'));

let code, err = '';
if (args.chrome) {
  const profile = mkdtempSync(join(tmpdir(), 'cors-preflight-'));
  const chrome = spawn(args.chrome, ['--headless=new', '--no-sandbox', '--no-first-run', `--user-data-dir=${profile}`,
                                     seed], { stdio: ['ignore', 'ignore', 'pipe'] });
  chrome.stderr.on('data', (d) => { err += d; });
  const until = Date.now() + 30000;
  while (!done() && Date.now() < until) await new Promise((r) => setTimeout(r, 200));
  chrome.kill();
  code = await new Promise((r) => chrome.on('close', (c, sig) => r(sig || c)));
  rmSync(profile, { recursive: true, force: true });
} else {
  // The host's profile, fresh for this case (testing/README.md).
  const userData = mkdtempSync(join(tmpdir(), 'cors-preflight-host-'));
  const host = spawn(args.host, ['--engine', args.engine, '--net-process', join(dirname(args.host), 'apiclient-net-process'),
                                 ...(args['additional-trust-anchors'] ? ['--additional-trust-anchors', args['additional-trust-anchors']] : []),
                                 '--store', args.store, '--user-data-dir', userData, '--seed', seed],
                     { stdio: ['ignore', 'pipe', 'pipe'],
                       env: { ...process.env, NO_PROXY: '127.0.0.1,localhost', no_proxy: '127.0.0.1,localhost' } });
  host.stdout.resume();
  host.stderr.on('data', (d) => { err += d; });
  code = await new Promise((r) => host.on('close', (c, sig) => r(sig || c)));
  rmSync(userData, { recursive: true, force: true });
}
server.close();
if (args.log) writeFileSync(args.log, err);

const opts = sends.filter((s) => s.method === 'OPTIONS'), puts = sends.filter((s) => s.method === 'PUT');
const field = (s, n) => { const i = s.headers.findIndex((h, j) => j % 2 === 0 && h.toLowerCase() === n); return i < 0 ? null : s.headers[i + 1]; };
const report = sends.find((s) => s.path.startsWith('/done?'));
const rows = [
  ['the first PUT is preflighted', opts.length >= 1 && field(opts[0], 'access-control-request-method') === 'PUT' &&
     field(opts[0], 'access-control-request-headers') === 'x-a' && field(opts[0], 'cookie') === null,
   opts[0] ? JSON.stringify(opts[0].headers) : 'no OPTIONS'],
  ['the cache answers the second preflight; the ungranted header asks again', opts.length === 2 &&
     field(opts[1], 'access-control-request-headers') === 'x-b', `${opts.length} OPTIONS`],
  ['the refused PUT never leaves', puts.length === 2, `${puts.length} PUTs`],
  ['the page read each outcome', report?.path === '/done?ok1,ok2,error', report?.path || 'no report'],
];
for (const [what, ok, detail] of rows) console.log(`  ${ok ? 'PASS' : 'FAIL'} ${what} (${detail})`);
console.log(`  ${args.chrome ? 'chrome' : 'host'} ended ${code}; its last line: ${err.trim().split('\n').pop()}`);
process.exit(rows.every((r) => r[1]) ? 0 : 1);
