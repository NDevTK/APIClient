// The cleartext HTTP/1.1 head against real Chrome's: one loopback server serves a page that fetches a GET, a
// bodyless DELETE and POST, a POST with a body, and a cross-origin PUT with a page field `X-A` (preflighted), then `/end`. Chrome
// loads it headed from a fresh profile (chrome_launch.mjs), then apiclient-host --seed loads it, on the same
// port, and each request's head (Node's rawHeaders: names as sent, in order, with their values) is compared
// between the two. Chrome's `/favicon.ico` has no host counterpart and is not compared.
//
//   node testing/wire_h1_native.mjs --chrome <binary> --host <apiclient-host> --engine <qjs.cwasm>
"use strict";
import { createServer } from 'node:http';
import { launchChrome } from './chrome_launch.mjs';
import { hostArguments, hostSession, report } from './host_session.mjs';

const args = hostArguments('wire_h1_native.mjs', ['chrome', 'host']);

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
            '.then(function () { return fetch("/pb", {method: "POST", body: "a=1&b=2"}); })' +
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
  const c = launchChrome(args.chrome, seed, ['--no-proxy-server']);
  const until = Date.now() + 30000;
  while (!ended() && Date.now() < until) await new Promise((r) => setTimeout(r, 200));
  await c.stop();
}
const host = [];
run = host;
const session = await hostSession(args, seed, { done: ended });
server.close();

const head = (raw) => {
  const out = [];
  for (let i = 0; i < raw.length; i += 2)
    out.push(`${raw[i]}: ${raw[i + 1]}`);
  return out;
};
const rows = [];
for (const [k, raw] of chrome) {
  const mine = host.find(([hk]) => hk === k);
  const want = head(raw), got = mine ? head(mine[1]) : null;
  const same = got !== null && got.length === want.length && got.every((l, i) => l === want[i]);
  // Every field that differs, by position, so one difference hides none behind it.
  const diffs = got === null ? [] : [...Array(Math.max(want.length, got.length)).keys()]
    .filter((i) => want[i] !== got[i])
    .map((i) => `field ${i}: Chrome \`${want[i] ?? '(none)'}\`, host \`${got[i] ?? '(none)'}\``);
  rows.push([`${k}: the host's head is Chrome's`, same,
             got === null ? 'the host never sent it'
                          : same ? `${want.length} fields` : `${diffs.length} of ${want.length} fields differ: ${diffs.join('; ')}`]);
}
rows.push(['the host sent no request Chrome did not', host.every(([k]) => chrome.some(([ck]) => ck === k)),
           `host: ${JSON.stringify(host.map(([k]) => k))}`]);
rows.push(['Chrome reached the page\'s end', chrome.some(([k]) => k === 'GET /end'), `${chrome.length} requests`]);
report(rows, session);
