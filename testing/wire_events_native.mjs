// A page's event streams, its cache modes, its requests to another site and those that it gives up, against real Chrome's over HTTP/1.1: one loopback server
// serves a page that fetches with each cache mode, opens event streams that end, move, fail and are closed, and aborts a fetch(). Chrome
// loads it headed from a fresh profile, then apiclient-host --seed on the same port, and what each sent is compared, request by request
// with its fields in order, what the page saw, and which connections were closed on an answer that was still to come.
//
//   node testing/wire_events_native.mjs --chrome <binary> --host <apiclient-host>
"use strict";
import { createServer } from 'node:http';
import { launchChrome } from './chrome_launch.mjs';
import { hostArguments, hostSession, report } from './host_session.mjs';

const args = hostArguments('wire_events_native.mjs', ['chrome', 'host']);

const PAGE = `<!doctype html><script>(async () => {
const said = [], other = "http://127.0.0.1:" + location.port;
const asks = async (name, url, init) => {
  try { const r = await fetch(url, init); said.push([name, r.status, await r.text()]); } catch (e) { said.push([name, e.name, e.message]); }
};
for (const cache of ["default", "no-store", "reload", "no-cache", "force-cache"]) for (const n of [1, 2]) await asks(cache, "/cached?" + cache, { cache });
await asks("only", "/cached?default", { cache: "only-if-cached", mode: "same-origin" });
await asks("none", "/cached?none", { cache: "only-if-cached", mode: "same-origin" });
await asks("stale", "/stale", {});
await asks("stale", "/stale", { cache: "force-cache" });
for (const url of ["/keeps?max-age=0", "/keeps?max-age=100"]) {
  await asks("keeps", url);
  for (const [name, value] of [["If-None-Match", '"e"'], ["If-None-Match", '"f"'], ["If-Match", '"e"'], ["If-Range", '"e"']])
    for (const cache of ["default", "force-cache"]) await asks(name + " " + cache, url, { headers: { [name]: value }, cache });
  await asks("keeps still", url);
}
await asks("posts", "/posts", { method: "POST", body: "x", cache: "no-store" });
await asks("asks first", other + "/cors", { method: "PUT", body: "x", cache: "no-cache" });
await asks("moves", "/moves", { cache: "no-store" });
await asks("gives up", "/open?fetch", { signal: AbortSignal.timeout(300) });
const xhr = new XMLHttpRequest();
xhr.open("GET", "/open?xhr");
xhr.send();
await new Promise(done => setTimeout(done, 200));
xhr.abort();

await new Promise(done => { const i = new Image(); i.onerror = done; i.src = other + "/image"; });
await new Promise(done => { const i = new Image(); i.crossOrigin = ""; i.onerror = done; i.src = other + "/image?cors"; });
await new Promise(done => { const s = document.createElement("script"); s.onload = done; s.src = "/away?script"; document.head.append(s); });

const streams = (name, url, init, until) => new Promise(done => {
  const s = new EventSource(url, init);
  const heard = e => {
    said.push([name, e.type, e.data, e.lastEventId, e.origin, s.readyState]);
    if (until(e, s)) { s.close(); done(); }
  };
  for (const type of ["open", "message", "error", "named"]) s.addEventListener(type, heard);
});
const fails = (e, s) => e.type === "error" && s.readyState === 2;
await streams("ends", "/events?x=1#f", undefined, fails);
await streams("another's", other + "/other", { withCredentials: true }, e => e.type === "message");
await streams("refused", other + "/refused", undefined, fails);
await streams("no stream", "/wrong", undefined, fails);
await streams("moves", "/moves-away", undefined, e => e.type === "error");
await streams("breaks", "/breaks", undefined, (e, s) => e.type === "message" && e.data === "2");
await fetch("/end", { method: "POST", body: JSON.stringify(said) });
})()</script>`;

const LEFT_OUT = /^(sec-ch-ua|user-agent|accept-encoding|accept-language|connection|host)/i;
/* What one browser sent, how often it asked for each address, and which connections it closed. */
let run = null, asked = {}, closed = [];

const wait = (ms) => new Promise((r) => setTimeout(r, ms));
const EVENTS = { 'content-type': 'text/event-stream', 'cache-control': 'max-age=100' };
const server = createServer(async (req, res) => {
  if (req.url === '/favicon.ico') { res.writeHead(404); return res.end(); }
  if (req.url === '/') { res.writeHead(200, { 'content-type': 'text/html' }); return res.end(PAGE); }
  const fields = [];
  for (let i = 0; i < req.rawHeaders.length; i += 2) if (!LEFT_OUT.test(req.rawHeaders[i])) fields.push(`${req.rawHeaders[i]}: ${req.rawHeaders[i + 1]}`);
  if (req.url === '/end') {
    let body = '';
    req.on('data', (d) => { body += d; });
    return req.on('end', () => {
      for (const [i, of] of JSON.parse(body).entries()) run.push([`the page saw ${i}: ${of[0]}`, ...of]);
      run.over = true;
      res.end();
    });
  }
  run.push([`${run.length} ${req.method} ${req.url}`, ...fields]);
  const n = asked[req.url] = (asked[req.url] ?? 0) + 1;
  const [path] = req.url.split('?');
  const goes = (status, headers, body = '') => { res.writeHead(status, headers); res.end(body); };
  const own = { 'access-control-allow-origin': req.headers.origin ?? '*', 'access-control-allow-credentials': 'true' };
  if (path === '/cached') return goes(200, { 'cache-control': 'max-age=100', etag: '"e"' }, String(n));
  if (path === '/stale') return goes(200, { 'cache-control': 'max-age=0', etag: '"e"' }, String(n));
  if (path === '/keeps') {
    const head = { 'cache-control': req.url.slice('/keeps?'.length), etag: '"e"' };
    return req.headers['if-none-match'] === undefined ? goes(200, head, String(n)) : goes(304, head);
  }
  if (path === '/cors') return goes(200, { ...own, 'access-control-allow-methods': 'PUT' }, 'cors');
  if (path === '/away') return goes(302, { location: `http://127.0.0.1:${server.address().port}/script` });
  if (path === '/script') return goes(200, { 'content-type': 'text/javascript' });
  if (path === '/moves') return goes(302, { location: '/posts' });
  if (path === '/moves-away') return goes(302, { location: `http://127.0.0.1:${server.address().port}/moved` });
  if (path === '/moved') return goes(200, { ...EVENTS, 'access-control-allow-origin': '*' }, 'data: moved\n\n');
  if (path === '/refused') return goes(200, EVENTS, 'data: x\n\n');
  if (path === '/wrong') return goes(200, { 'content-type': 'text/plain' }, 'data: x\n\n');
  if (path === '/open' || path === '/other') {
    res.on('close', () => closed.push(req.url));
    if (path === '/other') { res.writeHead(200, { ...EVENTS, ...own }); res.write('data: o\n\n'); }
    return undefined;
  }
  if (path === '/breaks') {
    res.writeHead(200, EVENTS);
    res.write(`retry: 100\nid: ${n}\ndata: ${n}\n\n`);
    if (n === 1) { await wait(50); res.destroy(); }
    return undefined;
  }
  if (path !== '/events') return goes(200, {}, 'plain');
  if (n === 3) return goes(204, {});
  res.writeHead(200, EVENTS);
  const euro = Buffer.from('data: \u20ac\n\n');
  const parts = n === 2 ? ['data: again\n\ndata: unfinished\n']
    : ['\ufeffretry: 200\n: c\nid: 1\ndata: a\ndata:b\n\n', 'event: named\r', '\ndata: x\r\r', euro.subarray(0, 7), euro.subarray(7), 'id: 7\u00e9\ndata: last\n\n'];
  for (const part of parts) { res.write(part); await wait(60); }
  res.end();
});
await new Promise((r) => server.listen(0, '127.0.0.1', r));
const seed = `http://localhost:${server.address().port}/`;
const ended = () => run.over === true;
const chrome = run = [];
const c = launchChrome(args.chrome, seed, ['--no-proxy-server']);
for (const until = Date.now() + 40000; !ended() && Date.now() < until;) await wait(200);
const chromeClosed = closed.sort();
await c.stop();
asked = {};
closed = [];
const host = run = [];
const last = await hostSession(args, seed, { done: ended, ms: 40000 });
server.close();
chrome.push(["closed", ...chromeClosed]);
host.push(["closed", ...closed.sort()]);

const rows = [["Chrome reached the page's end", chrome.over === true, `${chrome.length} things`]];
for (let i = 0; i < Math.max(chrome.length, host.length); i++) {
  const [want, got] = [chrome[i], host[i]].map((of) => JSON.stringify(of ?? 'nothing'));
  rows.push([(chrome[i] ?? host[i])[0], want === got, want === got ? want.slice(0, 160) : `Chrome ${want}, host ${got}`]);
}
report(rows, last);
