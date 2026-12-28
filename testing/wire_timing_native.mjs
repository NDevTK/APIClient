// What a page is told of the times and sizes of its navigation and of all that it loads, against real Chrome's over HTTP/1.1: one loopback
// server serves pages that lead to each other by an address, a reload, redirects and the history, and one that loads by each kind of
// element and call, from its own origin and from another that allows it to be told, or does not. Of a time what is compared is whether it is 0
// and whether each comes in its order, since no two loads take the same.
//
//   node testing/wire_timing_native.mjs --chrome <binary> [--host <apiclient-host>] [--log <file>]
"use strict";
import { readFileSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { gzipSync } from 'node:zlib';
import { launchChrome } from './chrome_launch.mjs';
import { hostArguments, hostSession, report } from './host_session.mjs';

const args = hostArguments('wire_timing_native.mjs', ['chrome'], ' [--host <apiclient-host>] [--log <file>]');
const nap = (ms) => new Promise((r) => setTimeout(r, ms));

/* The page's own part: what of an entry is the same in each run. */
const TOLD = `const TIMES = ["redirectStart", "redirectEnd", "fetchStart", "domainLookupStart", "domainLookupEnd", "connectStart", "secureConnectionStart", "connectEnd", "requestStart",
  "firstInterimResponseStart", "responseStart", "finalResponseHeadersStart", "responseEnd", "domInteractive", "domContentLoadedEventStart", "domContentLoadedEventEnd", "domComplete", "loadEventStart", "loadEventEnd"];
const FACTS = ["entryType", "initiatorType", "deliveryType", "nextHopProtocol", "renderBlockingStatus", "contentType", "contentEncoding", "transferSize", "encodedBodySize", "decodedBodySize", "responseStatus", "type", "redirectCount"];
const told = (of) => {
  const times = TIMES.map((name) => of[name]).filter((time) => time), ends = of.startTime + of.duration;
  return { zero: TIMES.filter((name) => of[name] === 0).join(), order: times.every((time, i) => i === 0 || time >= times[i - 1]), starts: of.startTime <= times[0],
    ends: Math.abs(ends - (of.entryType === "navigation" ? of.loadEventEnd : of.responseEnd)) < 0.2, server: JSON.stringify(of.serverTiming), ...Object.fromEntries(FACTS.map((name) => [name, of[name]])) };
};
const place = (address) => address.replace(/:\\d+/, "").replace("http://", "").slice(0, 60);
const tells = (step, what) => fetch("/told", { method: "POST", keepalive: true, body: JSON.stringify([step, what]) });
const waits = (ms) => new Promise((done) => setTimeout(done, ms));`;

const GOES = { first: 'location.href = "/packed"', packed: 'location.reload()', again: 'location.href = "/moves"', moved: 'location.href = "/far"', far: 'history.go(-1)', back: `location.href = "http://localhost:" + location.port + "/loads"` };
const NEXT = ['first', 'packed', 'again', 'moved', 'far', 'back'];
const PAGE = (step) => `<!doctype html><meta charset=utf-8><title>${step}</title><p>a text</p><script>${TOLD}
addEventListener("load", async () => {
  await waits(200);
  for (let n = 0; n < 40 && performance.getEntriesByType("paint").length < 2; n++) await waits(50);
  const [of] = performance.getEntriesByType("navigation"), { type, redirectCount } = performance.navigation;
  await tells("${step}", { name: place(of.name), ...told(of), older: [type, redirectCount], paints: performance.getEntriesByType("paint").map((of) => of.name).join(), late: performance.now() > of.responseStart });
  ${GOES[step]};
});</script>`;

const LOADS = `<!doctype html><meta charset=utf-8><title>loads</title><link rel=stylesheet href="/sheet?head"><script src="/script?head"></script>
<style>@font-face { font-family: own; src: url(/font) } #styled { background: url(/image?style); font-family: own }</style><body><p id=styled>text</p><script>${TOLD}
const other = "http://127.0.0.1:" + location.port, page = document.body;
const adds = (name, more) => new Promise((done) => { const of = document.createElement(name); of.onload = of.onerror = () => setTimeout(done, 50); Object.assign(of, more); page.append(of); });
addEventListener("load", async () => {
  await waits(300);
  const image = (src, more) => adds("img", { src, ...more }), gets = async (url, init) => { try { await (await fetch(url, init)).text(); } catch {} await waits(50); };
  await image("/image?1"); await image("/image?1"); await image("/none"); await image(other + "/image?2"); await image(other + "/image?allowed"); await image(other + "/image?listed"); await image(other + "/image?cors", { crossOrigin: "" });
  await image("data:image/svg+xml,<svg xmlns='http://www.w3.org/2000/svg'/>"); await image("http://127.0.0.1:1/refused");
  await adds("link", { rel: "stylesheet", href: "/sheet?imports" }); await adds("link", { rel: "preload", as: "script", href: "/script?ahead" }); await adds("link", { rel: "prefetch", href: "/script?later" });
  await adds("script", { src: "/script?late" }); await adds("script", { src: "/module", type: "module" }); await adds("script", { src: other + "/script?allowed" });
  await adds("iframe", { src: "/inner" }); await adds("iframe", { src: other + "/inner?other" }); await adds("iframe", { srcdoc: "x" });
  await gets("/data"); await gets("/data?kept"); await gets("/data?kept"); await gets("/wrong"); await gets("/data?posts", { method: "POST", body: "x" }); await gets("/moves-data"); await gets("/data?packed"); await gets("/slow");
  await gets(other + "/data?none"); await gets(other + "/data?cors"); await gets(other + "/data?cors-allowed"); await gets(other + "/data?opaque", { mode: "no-cors" }); await gets(other + "/data?opaque-allowed", { mode: "no-cors" });
  await gets("/away?cors"); await gets("/away?cors-allowed"); await gets("/gives-up", { signal: AbortSignal.timeout(100) }); await gets("blob:nothing");
  await new Promise((done) => { const of = new XMLHttpRequest(); of.open("GET", "/data?exchange"); of.onloadend = () => setTimeout(done, 50); of.send(); });
  navigator.sendBeacon("/data?beacon", "x"); await waits(200);
  await new Promise((done) => { const of = new Worker("/worker"); of.onmessage = () => setTimeout(done, 100); });
  await new Promise((done) => { const of = new EventSource("/events"); of.onmessage = () => { of.close(); setTimeout(done, 100); }; });
  const all = performance.getEntriesByType("resource").filter((of) => !of.name.endsWith("/favicon.ico"));
  await tells("loads", all.map((of) => [place(of.name), told(of)]));
  performance.clearResourceTimings(); performance.setResourceTimingBufferSize(1);
  const full = []; performance.onresourcetimingbufferfull = () => full.push(performance.getEntriesByType("resource").length);
  const heard = []; new PerformanceObserver((list) => heard.push(...list.getEntries().map((of) => place(of.name)))).observe({ type: "resource" });
  await gets("/data?1"); await gets("/data?2"); await gets("/data?3"); await waits(100);
  await tells("buffer", [performance.getEntriesByType("resource").map((of) => place(of.name)), full, heard]);
});</script>`;

/* A picture of one point. */
const DOT = Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==', 'base64');
const FONT = readFileSync(new URL('../renderer/layout/tests/Ahem.ttf', import.meta.url));
let log = [], steps = 0;
const server = createServer((req, res) => {
  const [path, query = ''] = req.url.split('?'), port = server.address().port;
  const allows = query.endsWith('allowed') ? { 'timing-allow-origin': '*' } : query === 'listed' ? { 'timing-allow-origin': `http://a.test, ${`http://localhost:${port}`}` } : {};
  const goes = (type, body, more = {}, status = 200) => setTimeout(() => { res.writeHead(status, { ...(type && { 'content-type': type }), 'content-length': Buffer.byteLength(body), ...allows, ...more }); res.end(body); }, 15);
  const cors = query.startsWith('cors') ? { 'access-control-allow-origin': '*' } : {};
  if (path === '/told') { let body = ''; return req.on('data', (d) => { body += d; }).on('end', () => { log.push(JSON.parse(body)); res.end(); }); }
  if (path === '/first' || path === '/packed' || path === '/moved') {
    const page = PAGE(NEXT[Math.min(steps++, NEXT.length - 1)]), timing = { 'server-timing': 'db;dur=5.5;desc="a b", hit' };
    return path === '/packed' ? goes('text/html;charset=utf-8', gzipSync(page), { ...timing, 'content-encoding': 'gzip', 'cache-control': 'no-store' }) : goes('text/html', page, { ...timing, 'cache-control': 'no-store' });
  }
  if (path === '/moves') return goes('', '', { location: '/moved' }, 302);
  if (path === '/far') return goes('', '', { location: `http://127.0.0.1:${port}/moved` }, 302);
  if (path === '/loads') return goes('text/html', LOADS);
  if (path === '/image') return goes('image/png', DOT, cors);
  if (path === '/sheet') return goes('text/css', query === 'imports' ? '@import "/sheet?inner"; body { color: navy }' : 'p { color: green }');
  if (path === '/font') return goes('font/ttf', FONT);
  if (path === '/script') return goes('text/javascript; charset=utf-8', 'var x = 1;', { 'server-timing': 'a' });
  if (path === '/module') return goes('text/javascript', 'import "/script?imported"; export default 1;');
  if (path === '/inner') return goes('text/html', '<p>inner</p>');
  if (path === '/data') return query === 'packed' ? goes('application/json', gzipSync(JSON.stringify('x'.repeat(500))), { 'content-encoding': 'gzip' }) : goes('application/json', '{"a":1}', { ...cors, ...(query === 'kept' && { 'cache-control': 'max-age=1000' }) });
  if (path === '/wrong') return goes('text/plain', 'wrong', {}, 500);
  if (path === '/moves-data') return goes('', '', { location: '/data?moved' }, 307);
  if (path === '/away') return goes('', '', { location: `http://127.0.0.1:${port}/data?${query}` }, 302);
  if (path === '/slow') { res.writeHead(200, { 'content-type': 'text/plain' }); res.write('one'); return setTimeout(() => res.end('two'), 60); }
  if (path === '/gives-up') return undefined;
  if (path === '/worker') return goes('text/javascript', 'fetch("/data?worker").then((of) => of.text()).then(() => setTimeout(() => postMessage(performance.getEntriesByType("resource").length), 50));');
  if (path === '/events') { res.writeHead(200, { 'content-type': 'text/event-stream' }); return res.write('data: x\n\n'); }
  return goes('text/plain', 'nothing', {}, 404);
});
await new Promise((r) => server.listen(0, '127.0.0.1', r));
const seed = `http://localhost:${server.address().port}/first`, ended = () => log.some(([step]) => step === 'buffer');

// With its back/forward cache Chrome shows a page as it was left, and loads nothing.
const chrome = launchChrome(args.chrome, seed, ['--no-proxy-server', '--disable-features=BackForwardCache']);
for (const until = Date.now() + 40000; !ended() && Date.now() < until;) await nap(200);
await chrome.stop();
const wants = log;
log = []; steps = 0;
let session, gets = wants;
if (args.host) { session = await hostSession(args, seed, { done: ended, ms: 60000, extra: ['--disable-solver'] }); gets = log; }
server.close(); server.closeAllConnections();
if (args.log) writeFileSync(args.log, JSON.stringify({ wants, gets }, null, 1));

/* A row for each page, and for each thing that the last one loaded. */
const flat = (all) => new Map(all.flatMap(([step, of]) => step === 'loads' ? of.map(([name, facts]) => [`loads ${name}`, facts]) : [[step, of]]));
const [want, got] = [wants, gets].map(flat), rows = [['Chrome came to the end', wants.some(([step]) => step === 'buffer'), `${want.size} things`]];
for (const name of new Set([...want.keys(), ...got.keys()])) {
  // Chrome's own times are not always in their order.
  const [a, b] = [want.get(name), got.get(name)], keys = Object.keys({ ...a, ...b }).filter((key) => key !== 'order' || a?.order !== false), differs = keys.filter((key) => JSON.stringify(a?.[key]) !== JSON.stringify(b?.[key]));
  rows.push([name, differs.length === 0 && !!a && !!b, !a ? 'Chrome has none' : !b ? 'the host has none' : differs.map((key) => `${key}: Chrome ${JSON.stringify(a[key])}, host ${JSON.stringify(b[key])}`).join('; ')]);
}
report(rows, session);
