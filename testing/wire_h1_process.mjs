// The network process's cleartext HTTP/1.1 requests against real Chrome's, byte for byte. One loopback listener
// reads each request's raw head and body: Chrome loads its page, which fetches a GET, a bodyless DELETE, a
// bodyless POST, a POST with a body and a cross-origin PUT with a page field (preflighted), then `/end`; then
// testing/native/net_send_replay.rs sends the same requests through the sandboxed network process, each with
// Chrome's header list less the fields the process frames itself (Host, Connection, Content-Length), plus the
// `priority` field the zone composes for HTTP/2, which an HTTP/1.1 send drops, and Chrome's body. Each request's
// line, head and body are compared. Chrome's headless `User-Agent` token is replayed as Chrome sent it.
//
//   node testing/wire_h1_process.mjs --chrome <binary> --process <apiclient-net-process>
//                                    --replay <net_send_replay> --ca-bundle <pem> [--out <capture.json>]
"use strict";
import { spawn } from 'node:child_process';
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:net';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

const args = {};
for (let i = 2; i < process.argv.length; i += 2) args[process.argv[i].replace(/^--/, '')] = process.argv[i + 1];
if (!args.chrome || !args.process || !args.replay || !args['ca-bundle']) {
  console.log('usage: node testing/wire_h1_process.mjs --chrome <binary> --process <apiclient-net-process> ' +
              '--replay <net_send_replay> --ca-bundle <pem> [--out <capture.json>]');
  process.exit(2);
}

let port = 0;
let run = null;
const page = () => '<script>fetch("/g").then(function () { return fetch("/d", {method: "DELETE"}); })' +
  '.then(function () { return fetch("/p", {method: "POST"}); })' +
  '.then(function () { return fetch("/pb", {method: "POST", body: "a=1&b=2"}); })' +
  `.then(function () { return fetch("http://localhost:${port}/u", {method: "PUT", headers: {"X-A": "1"}}); })` +
  '.then(function () { return fetch("/end"); });</script>';

// A minimal HTTP/1.1 server over raw sockets, so each request's bytes are kept as sent.
const server = createServer((sock) => {
  let buf = Buffer.alloc(0);
  sock.on('data', (d) => {
    buf = Buffer.concat([buf, d]);
    for (;;) {
      const end = buf.indexOf('\r\n\r\n');
      if (end < 0) return;
      const head = buf.subarray(0, end + 4).toString('latin1');
      const m = /\r\ncontent-length: *(\d+)\r\n/i.exec(head);
      const len = m ? Number(m[1]) : 0;
      if (buf.length < end + 4 + len) return;
      const body = buf.subarray(end + 4, end + 4 + len).toString('latin1');
      buf = buf.subarray(end + 4 + len);
      const [method, target] = head.split(' ');
      if (target !== '/favicon.ico' && run) run.push({ head, body });
      const html = target === '/';
      const content = html ? page() : 'x';
      const fields = html
        ? 'Content-Type: text/html\r\nCache-Control: no-store\r\n'
        : 'Access-Control-Allow-Origin: *\r\nAccess-Control-Allow-Methods: DELETE, PUT\r\n' +
          'Access-Control-Allow-Headers: x-a\r\nCache-Control: no-store\r\n';
      sock.write(`HTTP/1.1 200 OK\r\n${fields}Content-Length: ${Buffer.byteLength(content)}\r\n\r\n` +
                 (method === 'HEAD' ? '' : content));
    }
  });
  sock.on('error', () => {});
});
await new Promise((r) => server.listen(0, '127.0.0.1', r));
port = server.address().port;
const seed = `http://127.0.0.1:${port}/`;

const chrome = [];
run = chrome;
{
  const profile = mkdtempSync(join(tmpdir(), 'wire-h1-process-'));
  const c = spawn(args.chrome, ['--headless=new', '--no-sandbox', '--no-first-run', `--user-data-dir=${profile}`, seed],
                  { stdio: 'ignore' });
  const until = Date.now() + 30000;
  while (!chrome.some((r) => r.head.startsWith('GET /end ')) && Date.now() < until) {
    await new Promise((r) => setTimeout(r, 200));
  }
  c.kill();
  await new Promise((r) => c.on('close', r));
  // Chrome's child processes may still be writing the profile as they end.
  for (let tries = 0; ; tries++) {
    try {
      rmSync(profile, { recursive: true, force: true });
      break;
    } catch (e) {
      if (tries === 20) throw e;
      await new Promise((r) => setTimeout(r, 500));
    }
  }
}
if (!chrome.some((r) => r.head.startsWith('GET /end '))) {
  console.log('FAIL: Chrome did not reach /end');
  process.exit(1);
}

// The replay: each of Chrome's requests, its fields less the framing ones, plus the zone's `priority`.
const framing = new Set(['host', 'connection', 'content-length']);
let script = `endpoint\t127.0.0.1:${port}:127.0.0.1\nendpoint\tlocalhost:${port}:127.0.0.1\n`;
for (const { head, body } of chrome) {
  const lines = head.split('\r\n').filter((l) => l);
  const [method, target] = lines[0].split(' ');
  const hostLine = lines.find((l) => /^host:/i.test(l));
  const authority = hostLine.slice(hostLine.indexOf(':') + 1).trim();
  script += `request\t${method}\thttp://${authority}${target}\t220\n`;
  for (const l of lines.slice(1)) {
    const i = l.indexOf(':');
    const name = l.slice(0, i);
    if (!framing.has(name.toLowerCase())) script += `header\t${name}\t${l.slice(i + 1).trim()}\n`;
  }
  script += 'header\tpriority\tu=1, i\n';
  if (body) script += `body\t${Buffer.from(body, 'latin1').toString('hex')}\n`;
  script += 'send\n';
}
const host = [];
run = host;
const replay = await new Promise((resolve) => {
  const c = spawn(args.replay, [args.process, args['ca-bundle'], seed], { stdio: ['pipe', 'pipe', 'inherit'] });
  let out = '';
  c.stdout.on('data', (d) => { out += d; });
  c.on('exit', (code) => resolve({ code, out }));
  c.stdin.end(script);
});
server.close();
if (args.out) writeFileSync(args.out, JSON.stringify({ port, chrome, host, replay: replay.out }, null, 1));
console.log(replay.out.trim());
let diffs = 0;
if (replay.code !== 0) { console.log(`FAIL: net_send_replay exited ${replay.code}`); diffs++; }
if (host.length !== chrome.length) { console.log(`FAIL: ${host.length} requests replayed of ${chrome.length}`); diffs++; }
for (let i = 0; i < Math.min(host.length, chrome.length); i++) {
  const c = chrome[i], h = host[i];
  const line = c.head.split('\r\n')[0];
  if (c.head !== h.head || c.body !== h.body) {
    diffs++;
    console.log(`DIFF ${line}\n  chrome: ${JSON.stringify(c.head + c.body)}\n  host:   ${JSON.stringify(h.head + h.body)}`);
  } else {
    console.log(`same ${line} (${c.head.length} head bytes, ${c.body.length} body bytes)`);
  }
}
console.log(diffs ? `${diffs} difference(s)` : '0 differences');
process.exit(diffs ? 1 : 0);
