// The cleartext HTTP/1.1 head against real Chrome's: one loopback server serves a page that fetches a GET, a
// bodyless DELETE and POST, and a cross-origin PUT with a page field `X-A` (preflighted), then `/end`. Chrome
// loads it from a fresh profile, then apiclient-host --seed loads it, on the same port, and each request's
// head (Node's rawHeaders: names as sent, in order, with their values) is compared between the two. Chrome's
// headless `User-Agent` names `HeadlessChrome` where the host follows headful Chrome, so that one token is
// read as `Chrome`; Chrome's `/favicon.ico` has no host counterpart and is not compared.
//
//   (`--log <file>` writes the host's stderr there)
//   node testing/wire_h1_native.mjs --chrome <binary> --host <apiclient-host> --engine <qjs.wasm>
//                                   --store <object store> [--ca-bundle <pem>]
"use strict";
import { spawn } from 'node:child_process';
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';

const args = {};
for (let i = 2; i < process.argv.length; i += 2) args[process.argv[i].replace(/^--/, '')] = process.argv[i + 1];
if (!args.chrome || !args.host || !args.engine || !args.store) {
  console.log('usage: node testing/wire_h1_native.mjs --chrome <binary> --host <apiclient-host> --engine <qjs.wasm> ' +
              '--store <object store> [--ca-bundle <pem>]');
  process.exit(2);
}

let port = 0;
let run = null;
const server = createServer((req, res) => {
  if (run && req.url !== '/favicon.ico') run.push([`${req.method} ${req.url}`, req.rawHeaders]);
  const cors = { 'Access-Control-Allow-Origin': '*', 'Access-Control-Allow-Methods': 'DELETE, PUT',
                 'Access-Control-Allow-Headers': 'x-a', 'Cache-Control': 'no-store' };
  if (req.url === '/') {
    res.writeHead(200, { 'Content-Type': 'text/html', 'Cache-Control': 'no-store' });
    res.end('<script>fetch("/g").then(function () { return fetch("/d", {method: "DELETE"}); })' +
            '.then(function () { return fetch("/p", {method: "POST"}); })' +
            `.then(function () { return fetch("http://localhost:${port}/u", {method: "PUT", headers: {"X-A": "1"}}); })` +
            '.then(function () { return fetch("/end"); });</script>');
  } else {
    res.writeHead(200, cors);
    res.end('x');
  }
});
await new Promise((r) => server.listen(0, '127.0.0.1', r));
port = server.address().port;
const seed = `http://127.0.0.1:${port}/`;
const ended = () => run.some(([k]) => k === 'GET /end');

const chrome = [];
run = chrome;
{
  const profile = mkdtempSync(join(tmpdir(), 'wire-h1-'));
  const c = spawn(args.chrome, ['--headless=new', '--no-sandbox', '--no-first-run', `--user-data-dir=${profile}`, seed],
                  { stdio: 'ignore' });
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
  const userData = mkdtempSync(join(tmpdir(), 'wire-h1-host-'));
  const h = spawn(args.host, ['--engine', args.engine, '--net-process', join(dirname(args.host), 'apiclient-net-process'),
                              '--ca-bundle', args['ca-bundle'] || '/etc/ssl/certs/ca-certificates.crt',
                              '--store', args.store, '--user-data-dir', userData, '--seed', seed],
                  { stdio: ['ignore', 'pipe', 'pipe'], env: { ...process.env, NO_PROXY: '127.0.0.1,localhost',
                                                              no_proxy: '127.0.0.1,localhost' } });
  h.stdout.resume();
  h.stderr.on('data', (d) => { err += d; });
  code = await new Promise((r) => h.on('close', (c, sig) => r(sig || c)));
  rmSync(userData, { recursive: true, force: true });
}
server.close();
if (args.log) writeFileSync(args.log, err);

const head = (raw) => {
  const out = [];
  for (let i = 0; i < raw.length; i += 2)
    out.push(`${raw[i]}: ${raw[i] === 'User-Agent' ? raw[i + 1].replace('HeadlessChrome/', 'Chrome/') : raw[i + 1]}`);
  return out;
};
const rows = [];
for (const [k, raw] of chrome) {
  const mine = host.find(([hk]) => hk === k);
  const want = head(raw), got = mine ? head(mine[1]) : null;
  const same = got !== null && got.length === want.length && got.every((l, i) => l === want[i]);
  const at = got === null ? -1 : want.findIndex((l, i) => l !== got[i]);
  rows.push([`${k}: the host's head is Chrome's`, same,
             got === null ? 'the host never sent it'
                          : same ? `${want.length} fields` : `first difference at field ${at}: Chrome \`${want[at]}\`, ` +
                                                            `host \`${got[at]}\``]);
}
rows.push(['the host sent no request Chrome did not', host.every(([k]) => chrome.some(([ck]) => ck === k)),
           `host: ${JSON.stringify(host.map(([k]) => k))}`]);
for (const [what, ok, detail] of rows) console.log(`  ${ok ? 'PASS' : 'FAIL'} ${what} (${detail})`);
console.log(`  host ended ${code}; its last line: ${err.trim().split('\n').pop()}`);
process.exit(chrome.length > 0 && rows.every((r) => r[1]) ? 0 : 1);
