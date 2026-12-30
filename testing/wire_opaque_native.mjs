// What a page's elements have of answers of another origin that opaque-response blocking is about, asked for straight, by a service worker that answers with
// its own `fetch()` of them, and by one that has them of a cache: compared with what they have in Chrome.
//
//   node testing/wire_opaque_native.mjs --host <apiclient-host> --chrome <Chrome's binary>
"use strict";
import { spawn } from 'node:child_process';
import { mkdtempSync } from 'node:fs';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { deflateSync } from 'node:zlib';
import { removeProfile } from './chrome_launch.mjs';
import { hostArguments, killsLate, report } from './host_session.mjs';

const args = hostArguments('wire_opaque_native.mjs', ['host', 'chrome']);

/* A picture of 3 by 2 pixels. Nobody looks at the sums of its parts but a decoder. */
const crc = (bytes) => { let c = ~0; for (const b of bytes) { c ^= b; for (let i = 0; i < 8; i++) c = c >>> 1 ^ (c & 1 ? 0xedb88320 : 0); } return ~c >>> 0; };
const chunk = (name, data) => { const of = Buffer.concat([Buffer.from(name), data]), ends = Buffer.alloc(4), length = Buffer.alloc(4); ends.writeUInt32BE(crc(of)); length.writeUInt32BE(data.length); return Buffer.concat([length, of, ends]); };
const PICTURE = Buffer.concat([Buffer.from('\x89PNG\r\n\x1a\n', 'latin1'), chunk('IHDR', Buffer.from([0, 0, 0, 3, 0, 0, 0, 2, 8, 2, 0, 0, 0])), chunk('IDAT', deflateSync(Buffer.alloc(20))), chunk('IEND', Buffer.alloc(0))]);
const SCRIPT = 'ran = document.currentScript.dataset.of;', SHEET = 'i { color: rgb(1, 2, 3) }', nosniff = { 'x-content-type-options': 'nosniff' };
/* The answers of the other origin: type, body, and what else. */
const FILES = {
  picture: ['image/png', PICTURE], 'picture as html': ['text/html', PICTURE], 'picture without a type': ['', PICTURE], 'picture as text, nosniff': ['text/plain', PICTURE, nosniff],
  html: ['text/html', '<!doctype html><title>secret</title>'], 'html without a type': ['', '<!doctype html><title>secret</title>'], json: ['application/json', '{"secret": 1}'], 'json as text': ['text/plain', '{"secret": 1}'],
  'json, nosniff': ['application/json', '{"secret": 1}', nosniff], xml: ['text/xml', '<?xml version="1.0"?><secret/>'], script: ['text/javascript', SCRIPT], 'script as html': ['text/html', SCRIPT], 'script as csv': ['text/csv', SCRIPT],
  'script as text, nosniff': ['text/plain', SCRIPT, nosniff], sheet: ['text/css', SHEET], 'sheet as html': ['text/html', SHEET], 'sheet without a type': ['', SHEET],
  'the middle of a script': ['text/javascript', SCRIPT, { status: 206, 'content-range': 'bytes 9-48/99' }],
};
const WORKER = `oninstall = () => skipWaiting(); onactivate = (e) => e.waitUntil(clients.claim());
const kept = async (to) => { const c = await caches.open('v1'); await c.put(to, await fetch(to, { mode: 'no-cors' })); return c.match(to); };
onfetch = (e) => { const url = new URL(e.request.url); if (url.pathname !== '/by') return; const [way, name] = JSON.parse(decodeURIComponent(url.search.slice(1).split('&')[0])), to = 'http://b.localhost:' + url.port + '/' + encodeURIComponent(name);
  e.respondWith(way === 'worker' ? fetch(to, { mode: 'no-cors' }) : kept(to)); };`;
const PAGE = `<!doctype html><title>opaque</title><body><i>i</i><script>const said = [], names = ${JSON.stringify(Object.keys(FILES))}; let ran;
const shown = (tag, of) => new Promise((r) => { const e = document.createElement(tag); e.dataset.of = 'it'; ran = 'not'; e.onload = e.onerror = ({ type }) => r([type, tag === 'img' ? e.naturalWidth + ' by ' + e.naturalHeight : tag === 'script' ? 'ran ' + ran : getComputedStyle(document.querySelector('i')).color].join(' ')); if (tag === 'link') e.rel = 'stylesheet'; e[tag === 'link' ? 'href' : 'src'] = of; document.body.append(e); setTimeout(r, 9000, 'nothing came'); }).then((what) => { document.querySelectorAll('link').forEach((of) => of.remove()); return what; });
(async () => { try { await navigator.serviceWorker.register('/worker.js'); while (!navigator.serviceWorker.controller) await new Promise((r) => setTimeout(r, 20));
  for (const name of names) for (const way of ['itself', 'worker', 'cache']) { const of = way === 'itself' ? 'http://b.localhost:' + location.port + '/' + encodeURIComponent(name) : '/by?' + encodeURIComponent(JSON.stringify([way, name]));
    for (const tag of ['img', 'script', 'link']) said.push([name + ', ' + way + ', ' + tag, await shown(tag, of + (way === 'itself' ? '?' : '&') + tag)]); }
} catch (e) { said.push(['threw', String(e)]); } await fetch('/told', { method: 'POST', body: JSON.stringify(said) }); })();</script>`;

async function told(run) {
  let all = [], last = 'nothing';
  const over = new Promise((is) => { all = is; });
  const server = createServer((req, res) => {
    const path = decodeURIComponent(req.url.split('?')[0].slice(1)), sends = (type, body, { status = 200, ...more } = {}) => res.writeHead(status, { ...(type ? { 'content-type': type } : {}), 'cache-control': 'no-store', ...more }).end(body);
    last = `${req.headers.host} ${decodeURIComponent(req.url)}`;
    if (req.headers.host.startsWith('b.') && FILES[path]) return sends(...FILES[path]);
    if (path === '') return sends('text/html', PAGE);
    if (path === 'worker.js') return sends('text/javascript', WORKER);
    if (path !== 'told') return res.writeHead(404).end();
    let body = '';
    req.on('data', (of) => { body += of; }).on('end', () => { res.end(); all(JSON.parse(body)); });
    return undefined;
  });
  await new Promise((r) => server.listen(0, '127.0.0.1', r));
  const profile = mkdtempSync(join(tmpdir(), 'opaque-')), browser = run(profile, `http://a.localhost:${server.address().port}/`);
  const ended = new Promise((r) => browser.on('close', r));
  // Nobody else reads what the browser says, and it waits for that.
  browser.stderr.resume();
  const said = await Promise.race([over, ended.then(() => []), new Promise((r) => setTimeout(r, 90000, []))]);
  browser.kill('SIGTERM');
  const late = killsLate(browser, 20000);
  await ended;
  clearTimeout(late);
  server.closeAllConnections();
  server.close();
  await removeProfile(profile);
  return [new Map(said), last];
}

const env = Object.fromEntries(Object.entries(process.env).filter(([k]) => !/^https?_proxy$/i.test(k))), stdio = ['ignore', 'ignore', 'pipe'];
const [chrome] = await told((profile, address) => spawn(args.chrome, ['--headless', '--no-sandbox', '--no-first-run', '--no-proxy-server', `--user-data-dir=${profile}`, '--host-resolver-rules=MAP * 127.0.0.1', address], { stdio, env }));
const [ours, last] = await told((profile, address) => spawn(args.host, ['--user-data-dir', profile, '--host-resolver-rules', 'MAP * 127.0.0.1', '--disable-solver', '--seed', address], { stdio, env }));
const rows = [...new Set([...chrome.keys(), ...ours.keys()])].map((what) => {
  const [want, got] = [chrome, ours].map((of) => of.get(what));
  return [what, want === got, want === got ? want : `Chrome ${want}, host ${got}`];
});
rows.push(['Chrome said something of each', chrome.size === 9 * Object.keys(FILES).length, `${chrome.size} lines`]);
rows.push(['the page came to its end', ours.size === chrome.size, `the server heard of ${last} last`]);
report(rows);
