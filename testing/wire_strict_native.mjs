// Which hosts are never asked by plain HTTP, against real Chrome's (RFC 6797): those that said so by `Strict-Transport-Security`, and those of Chrome's
// own list. One port speaks both and notes by which each address was asked for. A page by plain HTTP asks in each way that it has, before the header
// came and behind it, and says what it heard. Then each browser goes first of all to a listed host by an address with http:, and once more where it has
// cookies of it: nothing at all may come in the clear. This browser is started twice then, and knows a
// host that stated it.
//
//   node testing/wire_strict_native.mjs --chrome <binary> --host <apiclient-host>
"use strict";
import { mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { launchChrome } from './chrome_launch.mjs';
import { hostArguments, hostSession, report } from './host_session.mjs';
import { plainAndSecure } from './plain_and_secure.mjs';

const args = hostArguments('wire_strict_native.mjs', ['chrome', 'host']);
const LISTED = 'pypi.org', NAMES = ['a.test', 'b.test', 'sub.b.test', 'c.test', 'sub.c.test', 'd.test', LISTED, `sub.${LISTED}`];

const PAGE = `<!doctype html><meta charset=utf-8><body><script>
const say = (k, v) => fetch('/said?' + encodeURIComponent(JSON.stringify([k, String(v).replaceAll('PORT', 'P')]))), wait = (n) => new Promise((r) => setTimeout(r, n));
const at = (host, path, scheme = 'http') => scheme + '://' + host + ':PORT/' + path;
const gets = async (k, host, how, path = k) => { try { const r = await fetch(at(host, path), how); await say(k, [r.status, r.type, r.redirected, r.url]); } catch (e) { await say(k, e.name); } };
const states = (host, value, scheme = 'https') => fetch(at(host, 'states?' + encodeURIComponent(value), scheme));
(async () => {
  await gets('before', 'b.test');
  await states('b.test', 'max-age=1000', 'http'); await gets('stated in the clear', 'b.test');
  for (const wrong of ['max-age=1000; max-age=2', 'includeSubDomains', 'max-age=x']) { await states('b.test', wrong); await gets('stated wrongly: ' + wrong, 'b.test'); }
  await states('b.test', 'max-age=1000'); await states('c.test', 'max-age=1000; includeSubDomains');
  await gets('behind it', 'b.test'); await gets('below it', 'sub.b.test'); await gets('below one with those', 'sub.c.test');
  await gets('with credentials', 'c.test', { credentials: 'include', mode: 'no-cors' });
  await gets('post', 'b.test', { method: 'POST', body: 'text' }); await gets('put', 'b.test', { method: 'PUT', body: 'text' });
  await gets('manual', 'b.test', { redirect: 'manual' }); await gets('error', 'b.test', { redirect: 'error' });
  await gets('led there', 'd.test', {}, 'led there?to=' + encodeURIComponent(at('b.test', 'led to')));
  for (const [tag, k] of [['img', 'image.png'], ['script', 'script.js'], ['iframe', 'frame.html']]) await new Promise((r) => { const e = document.createElement(tag); e.onload = () => say(k, 'load').then(r); e.onerror = () => say(k, 'error').then(r); e.src = at('b.test', k); document.body.append(e); });
  await new Promise((r) => { const x = new XMLHttpRequest(); x.onloadend = () => say('request', [x.status, x.responseURL]).then(r); x.open('GET', at('b.test', 'request')); x.send(); });
  await new Promise((r) => { const w = new WebSocket(at('b.test', 'socket', 'ws')); w.onerror = () => say('socket', 'error').then(r); });
  await states('b.test', 'max-age=0'); await gets('taken back', 'b.test');
  await gets('listed', '${LISTED}'); await gets('below a listed one', 'sub.${LISTED}');
  await fetch('/end');
})();
</script>`;

let all = [], isOver = false, isStated = false;
const answers = (scheme) => (req, res) => {
  const url = new URL(req.url, 'http://x'), name = decodeURIComponent(url.pathname.slice(1)), port = req.headers.host.split(':')[1];
  if (name === 'end') { isOver = true; return res.end(); }
  if (name === 'favicon.ico') return res.writeHead(404).end();
  if (name === 'said') { const [k, v] = JSON.parse(decodeURIComponent(url.search.slice(1))); all.push([k, `says ${v}`]); return res.end(); }
  const origin = req.headers.origin?.replace(port, 'P'), head = { 'access-control-allow-origin': '*', 'access-control-allow-methods': '*', 'cache-control': 'no-store' };
  if (name === '') return res.writeHead(200, { 'content-type': 'text/html' }).end(PAGE.replaceAll('PORT', port));
  isStated ||= name === 'states' && scheme === 'https' && req.headers.host.startsWith('d.test');
  if (name === 'states') return res.writeHead(200, { ...head, 'strict-transport-security': decodeURIComponent(url.search.slice(1)) }).end();
  all.push([name, `${req.method} by ${scheme} of ${req.headers.host.replace(port, 'P')}, Origin ${origin}, Upgrade-Insecure-Requests ${req.headers['upgrade-insecure-requests']}, Cookie ${req.headers.cookie}`]);
  if (!res) return undefined;
  if (url.searchParams.has('to')) return res.writeHead(302, { ...head, location: url.searchParams.get('to') }).end();
  if (name === 'signs in') return res.writeHead(200, { 'content-type': 'text/html', 'set-cookie': ['plain=1', 'safe=1; Secure'] }).end(`<script>setTimeout(() => { location = 'http://${LISTED}:${port}/typed'; }, 300)</script>`);
  if (name === 'typed') isOver = true;
  const kind = { png: 'image/svg+xml', js: 'text/javascript', html: 'text/html' }[name.split('.')[1]] ?? 'text/plain';
  return res.writeHead(200, { ...head, 'content-type': kind }).end(kind === 'image/svg+xml' ? '<svg xmlns="http://www.w3.org/2000/svg" width="1" height="1"/>' : '');
};
const server = await plainAndSecure(NAMES, answers);
const found = () => {
  const by = new Map();
  for (const [k, v] of all) by.set(k, [...(by.get(k) ?? []), v]);
  return new Map([...by].map(([k, v]) => [k, v.join(', ')]));
};
const rows = [];
let last;
for (const [what, seed, least] of [['the page', `http://a.test:${server.port}/`, 22], ['typed', `http://${LISTED}:${server.port}/typed`, 1],
  ['with cookies', `https://${LISTED}:${server.port}/signs%20in`, 2]]) {
  [all, isOver] = [[], false];
  let before = server.plain();
  const c = launchChrome(args.chrome, seed, server.chrome);
  for (const until = Date.now() + 40000; !isOver && Date.now() < until;) await new Promise((r) => setTimeout(r, 200));
  const chrome = found(), theirs = server.plain() - before;
  await c.stop();
  rows.push([`${what}: Chrome said enough`, isOver && chrome.size >= least, `${chrome.size} things`]);
  [all, isOver] = [[], false];
  before = server.plain();
  last = await hostSession(args, seed, { done: () => isOver, ms: 60000, extra: server.host });
  const host = found(), ours = server.plain() - before;
  for (const of of new Set([...chrome.keys(), ...host.keys()])) {
    const [want, got] = [chrome, host].map((all) => all.get(of));
    rows.push([`${what}: ${of}`, want === got, want === got ? want : `Chrome ${want}, host ${got}`]);
  }
  if (what !== 'the page') rows.push([`${what}: nothing comes in the clear`, theirs === 0 && ours === 0, `Chrome ${theirs} connections, host ${ours}`]);
}
// What a host stated is there at the next start of the browser.
const profile = mkdtempSync(join(tmpdir(), 'strict-hosts-'));
[all, isOver] = [[], false];
await hostSession(args, `https://d.test:${server.port}/states?max-age%3D1000`, { done: () => isStated, after: 1000, extra: server.host, profile });
const before = server.plain();
last = await hostSession(args, `http://d.test:${server.port}/typed`, { done: () => isOver, extra: server.host, profile });
rows.push(['the next start: nothing comes in the clear', isOver && server.plain() === before, JSON.stringify(all)]);
rmSync(profile, { recursive: true, force: true });
server.closes();
report(rows, last);
