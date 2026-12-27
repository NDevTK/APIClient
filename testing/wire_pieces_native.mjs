// Replies that a page reads as they come, against real Chrome's over HTTP/1.1: one loopback server serves a page that comes in pieces itself, as a
// slow server sends one, and sees what stands in it meanwhile. Then it reads bodies sent piece by piece with fetch() and XMLHttpRequest, gives
// some up, leaves long ones unread, asks for others again and follows redirects or not. Chrome loads it headed from a fresh profile, then
// apiclient-host --seed on the same port, and what is compared is what the page saw, what each asked for a second time, which connections were
// closed before their bodies were at an end, and which long bodies the server could send whole.
//
//   node testing/wire_pieces_native.mjs --chrome <binary> --host <apiclient-host>
"use strict";
import { createServer } from 'node:http';
import { launchChrome } from './chrome_launch.mjs';
import { hostArguments, hostSession, report } from './host_session.mjs';

const args = hostArguments('wire_pieces_native.mjs', ['chrome', 'host']);

/* What comes of the page before the script that does the rest: its parts stand behind waits, and cut a word, a tag and a character. What the
   document has by then is seen by its scripts and from a timer. */
const smile = Buffer.from('\u{1f600}');
const FIRST = [`<!doctype html><meta charset=utf-8><title>a</title><script>
const early = [], count = () => document.getElementsByTagName("*").length;
const sees = (what) => early.push([what, document.readyState, document.body?.textContent ?? null, count()]);
sees("begins");
document.addEventListener("readystatechange", () => early.push(["state", document.readyState]));
document.addEventListener("DOMContentLoaded", () => early.push(["DOMContentLoaded"]));
addEventListener("load", () => early.push(["load"]));
let last = 0, isSeen = false;
const looks = () => { if (isSeen) return; if (count() !== last) sees("looks"); last = count(); setTimeout(looks, 20); };
looks();
</script><img src="/first"><p id=a>one`,
` two <b>thr`, `ee</b><script src="/blocks"></script><script>sees("behind the script")</script><scr`,
Buffer.concat([Buffer.from('ipt>sees("cut in its tag")</script><i>'), smile.subarray(0, 2)]),
Buffer.concat([smile.subarray(2), Buffer.from('</i><script>sees("cut in a character"); isSeen = true;</script>')])];
const PAGE = `<script>(async () => {
const said = early, other = "http://127.0.0.1:" + location.port, wait = ms => new Promise(done => setTimeout(done, ms));
const gets = async (name, url, does, init) => {
  try { const r = await fetch(url, init); said.push([name, r.type, r.status, r.statusText]); await does(r, (...of) => said.push([name, ...of])); }
  catch (e) { said.push([name, e.name, e.message]); }
};
const reads = async (r, says) => {
  const reader = r.body.getReader();
  for (;;) { const { done, value } = await reader.read(); if (done) return says("end"); says(new TextDecoder().decode(value)); }
};
await gets("reads", "/pieces?reads", reads);
await gets("again", "/pieces?reads", reads);
document.cookie = "said=before";
await gets("cookie", "/cookie", async (r, says) => says(await r.text()));
await gets("text", "/pieces?text&type=text/plain", async (r, says) => says(await r.text()));
await gets("zipped", "/zipped", reads);
const locked = (r) => { try { r.body.getReader(); return "free"; } catch (e) { return e.name; } };
await gets("a stream behind text()", "/pieces?behind", async (r, says) => { const text = r.text(); says(locked(r), r.bodyUsed); says(await text); });
await gets("a stream behind json()", "/pieces?json", async (r, says) => { const json = r.json(); says(locked(r)); says(await json.catch((e) => e.name)); });
for (const redirect of ["follow", "manual", "error"]) for (const mode of ["cors", "no-cors", "same-origin"])
  for (const to of ["/moved", "/moved?nowhere", other + "/moved", other + "/moved?nowhere"])
    await gets([redirect, mode, to.replace(other, "other")], to, async (r, says) => says(r.redirected, r.url.replace(location.port, ""), r.body === null, [...r.headers].length, await r.text()), { redirect, mode });
await gets("another's", other + "/pieces?cors", reads);
await gets("another's, unread", other + "/pieces?opaque", async (r, says) => says(r.body, await r.text()), { mode: "no-cors" });
await wait(400);
await gets("another's again", other + "/pieces?opaque", async (r, says) => says(await r.text()), { mode: "no-cors" });
await gets("cut", "/cut?fetch", reads);
await gets("cut again", "/cut?fetch", async (r, says) => says(await r.text()));
const controller = new AbortController();
await gets("aborted", "/pieces?aborted&stays", async (r, says) => { const p = r.text(); await wait(100); controller.abort(); says(await p); }, { signal: controller.signal });
await gets("cancelled", "/pieces?cancelled&stays", async (r, says) => { const reader = r.body.getReader(); await reader.read(); says(await reader.cancel()); });
await gets("long", "/long?kept", async (r, says) => { await wait(1500); says((await r.arrayBuffer()).byteLength); });
await gets("long and unread", "/long?unread&store=no-store", async () => { await wait(1500); });

const xhr = (name, url, on = () => {}) => new Promise(done => {
  const x = new XMLHttpRequest();
  x.open("GET", url);
  for (const type of ["readystatechange", "progress", "load", "error", "abort", "loadend"]) x.addEventListener(type, e => {
    said.push([name, type, x.readyState, x.status, x.responseText.length > 99 ? x.responseText.length : x.responseText, e.loaded, e.total]);
    on(x, e);
    if (type === "loadend") done();
  });
  x.send();
});
await xhr("xhr", "/pieces?xhr&type=application/x-a");
await xhr("xhr of a text", "/pieces?plain&type=text/plain");
await xhr("xhr of a longer text", "/sniffed");
await xhr("xhr cut", "/cut?xhr");
await xhr("xhr aborted", "/pieces?left&stays&type=application/x-a", (x, e) => { if (e.type === "progress") x.abort(); });
await wait(300);
await fetch("/end", { method: "POST", body: JSON.stringify(said) });
})()</script>`;

const LONG = 8 << 20;
/* What the page of one browser saw, what was asked for, which connections it closed early, and which long bodies went out whole. */
let run = null, asked = [], closed = [], whole = [];

const wait = (ms) => new Promise((r) => setTimeout(r, ms));
const server = createServer(async (req, res) => {
  if (req.url === '/favicon.ico') { res.writeHead(404); return res.end(); }
  if (req.url === '/') {
    res.writeHead(200, { 'content-type': 'text/html' });
    /* A renderer begins behind the first. */
    for (const part of FIRST) { res.write(part); await wait(part === FIRST[0] ? 700 : 200); asked.push('the page goes on'); }
    return res.end(PAGE);
  }
  if (req.url === '/first' || req.url === '/blocks') {
    asked.push(req.url);
    /* Behind some of the timer's looks. */
    await wait(70);
    res.writeHead(200, { 'content-type': 'text/javascript' });
    return res.end('early.push(["blocks"]);');
  }
  if (req.url === '/end') {
    let body = '';
    req.on('data', (d) => { body += d; });
    return req.on('end', () => { run = JSON.parse(body); res.end(); });
  }
  asked.push(`${req.method} ${req.url}`);
  const { pathname, searchParams } = new URL(req.url, 'http://localhost');
  let isOver = false;
  res.on('close', () => { if (!isOver) closed.push(req.url); });
  const head = { 'content-type': searchParams.get('type') ?? 'text/x-a', 'cache-control': searchParams.get('store') ?? 'max-age=100', 'access-control-allow-origin': '*' };
  if (pathname === '/cookie') {
    isOver = true;
    res.writeHead(200, head);
    return res.end(String(req.headers.cookie));
  }
  if (pathname === '/moved') {
    isOver = true;
    res.writeHead(302, { ...head, ...!searchParams.has('nowhere') && { location: '/pieces?moved' } });
    return res.end('moved');
  }
  if (pathname === '/long') {
    res.writeHead(200, { ...head, 'content-length': LONG });
    res.end(Buffer.alloc(LONG, 'a'), () => { isOver = true; whole.push(req.url); });
    return;
  }
  if (pathname === '/zipped') {
    /* "aaa" and "bbb" as two stored blocks of deflate behind the header of gzip. */
    res.writeHead(200, { ...head, 'content-encoding': 'gzip' });
    const block = (last, text) => Buffer.concat([Buffer.from([last, text.length, 0, 255 - text.length, 255]), Buffer.from(text)]);
    res.write(Buffer.concat([Buffer.from([31, 139, 8, 0, 0, 0, 0, 0, 0, 3]), block(0, 'aaa')]));
    await wait(150);
    isOver = true;
    return res.end(Buffer.concat([block(1, 'bbb'), Buffer.from([0xd8, 0xa5, 0x86, 0xea, 6, 0, 0, 0])]));
  }
  res.writeHead(200, 'Well', { ...head, ...pathname === '/cut' && { 'content-length': 99 } });
  const parts = pathname === '/sniffed' ? ['a'.repeat(700), 'b'.repeat(700), 'c'.repeat(700)] : ['aaa', 'bbb', 'ccc'];
  res.flushHeaders();
  for (const part of parts) { await wait(150); if (!res.destroyed) res.write(part); }
  await wait(100);
  if (pathname === '/cut') { isOver = true; return res.destroy(); }
  if (searchParams.has('stays')) return;
  isOver = true;
  res.end();
});
await new Promise((r) => server.listen(0, '127.0.0.1', r));
const seed = `http://localhost:${server.address().port}/`;
const ended = () => run !== null;
const all = () => [...run ?? [], ...asked.map((of) => ['asked for', of]), ['closed', ...closed.sort()], ['sent whole', ...whole.sort()]];
const c = launchChrome(args.chrome, seed, ['--no-proxy-server']);
for (const until = Date.now() + 40000; !ended() && Date.now() < until;) await wait(200);
const chrome = all(), isThere = ended();
await c.stop();
[run, asked, closed, whole] = [null, [], [], []];
let host = null;
const last = await hostSession(args, seed, { done: () => { if (ended()) host ??= all(); return ended(); }, ms: 40000 });
host ??= all();
server.close();

const rows = [["Chrome reached the page's end", isThere, `${chrome.length} things`]];
for (let i = 0; i < Math.max(chrome.length, host.length); i++) {
  const [want, got] = [chrome[i], host[i]].map((of) => JSON.stringify(of ?? 'nothing'));
  rows.push([(chrome[i] ?? host[i])[0], want === got, want === got ? want.slice(0, 160) : `Chrome ${want}, host ${got}`]);
}
report(rows, last);
