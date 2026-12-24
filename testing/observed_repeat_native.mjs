// Two identical acts of the observed world are two fetches: apiclient-host --seed loads a loopback page whose
// script fetches `/n` twice in sequence, then `/c` twice at once (`Promise.all`), and the server answers both with
// `Cache-Control: no-store` and a body that counts its sends. The page reports each pair of bodies in one more
// fetch. The rows pass when each address reached the server twice and the page read both replies: `/n` in order
// (`/report?a=1&b=2`), `/c` in either order, since the two sends race. The control runs in the same page: `/f`,
// fresh for ten minutes, is fetched twice and reaches the server once, so a count of two is the zone fetching
// each act and not a zone that never answers locally. With `--chrome`, real Chrome loads the same page from a
// fresh profile instead, the oracle the rows are read against.
//
//   node testing/observed_repeat_native.mjs --host <apiclient-host> --engine <qjs.cwasm>
//   node testing/observed_repeat_native.mjs --chrome <binary>
"use strict";
import { createServer } from 'node:http';
import { launchChrome } from './chrome_launch.mjs';
import { hostArguments, hostSession, report } from './host_session.mjs';

const chromeAt = process.argv.indexOf('--chrome');
const args = chromeAt > 0 ? { chrome: process.argv[chromeAt + 1] } : hostArguments('observed_repeat_native.mjs', ['host'], ' | --chrome <binary>');

const PAGE = '<!doctype html><html><head><title>repeat</title></head><body><script>' +
  'function text(r) { return r.text(); }' +
  'function twice(path, report) {' +
  '  return fetch(path).then(text).then(function (a) {' +
  '    return fetch(path).then(text).then(function (b) { return fetch(report + "?a=" + a + "&b=" + b); });' +
  '  });' +
  '}' +
  'function together(path, report) {' +
  '  return Promise.all([fetch(path).then(text), fetch(path).then(text)]).then(function (v) {' +
  '    return fetch(report + "?a=" + v[0] + "&b=" + v[1]);' +
  '  });' +
  '}' +
  'twice("/n", "/report").then(function () { return together("/c", "/together"); })' +
  '  .then(function () { return twice("/f", "/control"); });' +
  '</script></body></html>';

const hits = new Map();
const reports = [];
const server = createServer((req, res) => {
  const u = new URL(req.url, 'http://x');
  const key = req.method + ' ' + u.pathname;
  hits.set(key, (hits.get(key) || 0) + 1);
  if (u.pathname === '/') {
    res.writeHead(200, { 'Content-Type': 'text/html; charset=utf-8', 'Cache-Control': 'no-store' });
    res.end(PAGE);
  } else if (u.pathname === '/n' || u.pathname === '/c') {
    res.writeHead(200, { 'Content-Type': 'text/plain', 'Cache-Control': 'no-store' });
    res.end(String(hits.get(key)));
  } else if (u.pathname === '/f') {
    res.writeHead(200, { 'Content-Type': 'text/plain', 'Cache-Control': 'max-age=600' });
    res.end(String(hits.get(key)));
  } else {
    reports.push(u.pathname + u.search);
    res.writeHead(204, { 'Cache-Control': 'no-store' });
    res.end();
  }
});
await new Promise((r) => server.listen(0, '127.0.0.1', r));
const seed = `http://127.0.0.1:${server.address().port}/`;

const done = () => reports.some((r) => r.startsWith('/control?'));
let session = null;
if (args.chrome) {
  // Chrome does not exit on its own; the page's last fetch is its end.
  const chrome = launchChrome(args.chrome, seed, ['--no-proxy-server']);
  const until = Date.now() + 30000;
  while (!done() && Date.now() < until) await new Promise((r) => setTimeout(r, 200));
  await chrome.stop();
} else {
  session = await hostSession(args, seed, { done });
}
server.close();

const n = hits.get('GET /n') || 0, c = hits.get('GET /c') || 0, f = hits.get('GET /f') || 0;
const control = reports.find((r) => r.startsWith('/control?'));
const rows = [
  ['each observed act of /n is sent', n === 2, `GET /n reached the server ${n} times`],
  ['the page read both replies', reports.includes('/report?a=1&b=2'), `reports: ${JSON.stringify(reports)}`],
  ['each of two outstanding acts of /c is sent', c === 2, `GET /c reached the server ${c} times`],
  ['the page read both outstanding replies',
   reports.includes('/together?a=1&b=2') || reports.includes('/together?a=2&b=1'),
   `reports: ${JSON.stringify(reports)}`],
  ['control: the fresh /f is answered by the cache', f === 1 && control === '/control?a=1&b=1',
   `GET /f reached the server ${f} times; control report ${control}`],
];
report(rows, session);
