// The toolbar's Reload, Stop, Back and Forward: apiclient-host --scripted-window presses them over pages of two sites, one of
// which never answers for some of them. The rows compare each request for a document with what Chrome 159.0.8154.112 sends
// for the same act, its back/forward cache off, and what the page there reads: its referrer, `history.length`,
// `history.state` and the scroll position. A page whose navigation was stopped is the person's again.
//
//   node testing/page_loading_native.mjs --host <apiclient-host> --engine <qjs.cwasm> [--log <file>]
"use strict";
import { spawn } from 'node:child_process';
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';

const args = {};
for (let i = 2; i < process.argv.length; i += 2) args[process.argv[i].replace(/^--/, '')] = process.argv[i + 1];
if (!args.host || !args.engine) {
  console.log('usage: node testing/page_loading_native.mjs --host <apiclient-host> --engine <qjs.cwasm> [--log <file>]');
  process.exit(2);
}

let port = 0, holds = false;
const said = [], held = [];
// Two bands of the window, a link and a button; each page says what it reads once it has loaded. The button says that it
// lives, scrolls it and gives its entry a state, which the page puts back as it starts, as a router does.
const page = (name, to) => `<!doctype html><title>${name}</title><style>body{margin:0;height:3000px}
a,button{position:fixed;left:0;width:600px;height:180px}a{top:60px}button{top:260px}</style><a href="${to}">${to}</a>
<button onclick="window.scrollTo(0,700);history.replaceState({of:'${name}'},'');navigator.sendBeacon('/lives/${name}')">${name}</button>
<script>if(history.state)history.replaceState(history.state,'');onload=()=>setTimeout(()=>navigator.sendBeacon('/reads/'+encodeURIComponent(
[document.referrer||'-',history.length,JSON.stringify(history.state),Math.round(scrollY)].join(' '))),200)</script>`;
const PAGES = {
  '/a': () => page('a', '/b?q=1'),
  '/b': () => page('b', `http://localhost:${port}/c`),
  '/c': () => page('c', '/held'),
};
const named = (url) => (url ?? '-').replace(`http://127.0.0.1:${port}`, 'near').replace(`http://localhost:${port}`, 'far');
const server = createServer((req, res) => {
  const { pathname } = new URL(req.url, 'http://x');
  if (req.method === 'POST') { said.push(named(decodeURIComponent(pathname.slice(1)))); return res.end(); }
  const h = req.headers;
  if (h['sec-fetch-dest'] === 'document')
    said.push(`GET ${named(`http://${h.host}${req.url}`)} referer=${named(h.referer)} site=${h['sec-fetch-site']} ` +
              `cookie=${h.cookie ?? '-'}`);
  if (pathname === '/held' || holds) return held.push(res);
  res.writeHead(PAGES[pathname] ? 200 : 404, { 'Content-Type': 'text/html', 'Cache-Control': 'no-store',
                                               'Set-Cookie': ['strict=1; SameSite=Strict', 'lax=1; SameSite=Lax'] });
  res.end(PAGES[pathname]?.() ?? '');
});
await new Promise((r) => server.listen(0, '127.0.0.1', r));
port = server.address().port;

const click = (x, y) => [`move ${x} ${y}`, 'press', 'release'];
const BACK = click(22, 54), FORWARD = click(54, 54), RELOAD = click(86, 54), STOP = RELOAD, LINK = click(200, 220), BUTTON = click(200, 420);
const JAR = 'cookie=strict=1; lax=1';
// What a step is, its presses, what the server is told in answer, and whether it holds every answer from then on.
const STEPS = [
  ['the address given', [], ['GET near/a referer=- site=none cookie=-', 'reads/- 1 null 0']],
  ['a reload of it', [RELOAD], [`GET near/a referer=- site=none ${JAR}`, 'reads/- 1 null 0']],
  ['a link', [LINK], [`GET near/b?q=1 referer=near/a site=same-origin ${JAR}`, 'reads/near/a 2 null 0']],
  ["the page's button", [BUTTON], ['lives/b']],
  ['a reload of its page', [RELOAD], [`GET near/b?q=1 referer=near/a site=same-origin ${JAR}`, 'reads/near/a 2 {"of":"b"} 700']],
  ['a link to another site', [LINK], ['GET far/c referer=near/ site=cross-site cookie=-', 'reads/near/ 3 null 0']],
  ['a reload there', [RELOAD], ['GET far/c referer=near/ site=cross-site cookie=lax=1', 'reads/near/ 3 null 0']],
  ['Back', [BACK], [`GET near/b?q=1 referer=near/a site=same-origin ${JAR}`, 'reads/near/a 3 {"of":"b"} 700']],
  ['Back again', [BACK], [`GET near/a referer=- site=none ${JAR}`, 'reads/- 3 null 0']],
  ['Forward', [FORWARD], [`GET near/b?q=1 referer=near/a site=same-origin ${JAR}`, 'reads/near/a 3 {"of":"b"} 700']],
  ['Forward again', [FORWARD], ['GET far/c referer=near/ site=cross-site cookie=lax=1', 'reads/near/ 3 null 0']],
  ['a link that is not answered', [LINK], [`GET far/held referer=far/c site=same-origin ${JAR}`]],
  ['Stop, and the page answers', [STOP, BUTTON], ['lives/c']],
  ['a reload that is not answered', [RELOAD], ['GET far/c referer=near/ site=cross-site cookie=lax=1'], true],
  ['Stop, and the page left answers', [STOP, BUTTON], ['lives/c'], false],
  ['Back from it', [BACK], [`GET near/b?q=1 referer=near/a site=same-origin ${JAR}`, 'reads/near/a 3 {"of":"b"} 700']],
];
const dir = mkdtempSync(join(tmpdir(), 'page-loading-'));
const net = join(dirname(args.host), 'apiclient-net-process' + (process.platform === 'win32' ? '.exe' : ''));
const bypass = '127.0.0.1,localhost';
const host = spawn(args.host, ['--engine', args.engine, '--net-process', net, '--user-data-dir', join(dir, 'profile'),
                               '--scripted-window', '-', '--seed', `http://127.0.0.1:${port}/a`],
                   { stdio: ['pipe', 'ignore', 'pipe'], env: { ...process.env, NO_PROXY: bypass, no_proxy: bypass } });
let err = '', gone = null;
host.stderr.on('data', (d) => { err += d; });
const ended = new Promise((r) => host.on('close', (c, sig) => r(gone = sig || String(c))));
const shown = () => [...err.matchAll(/^\[host\] @SHOWN .*\n/gm)].length;
const until = async (met) => {
  for (const end = Date.now() + 60000; !met() && gone === null && Date.now() < end;) await new Promise((r) => setTimeout(r, 50));
  return met();
};
const rows = [];
let at = 0, shows = 0;
for (const [what, acts, told, hold] of STEPS) {
  if (hold !== undefined) holds = hold;
  // Each press after a person's pause: the toolbar has drawn the button the last one left, and the zone has taken it.
  for (const press of acts) {
    await new Promise((r) => setTimeout(r, 500));
    host.stdin.write(press.map((a) => a + '\n').join(''));
  }
  at += told.length;
  // A page is pressed on once the window shows it.
  if (told.some((t) => t.startsWith('reads/'))) shows++;
  await until(() => said.length >= at && shown() >= shows);
  const got = said.slice(at - told.length, at);
  rows.push([`${what}: ${told.join(', then ')}`, got.join('\n') === told.join('\n'), got.join(', ') || 'nothing']);
  if (!rows.at(-1)[1]) break;
}
if (gone === null) host.stdin.write('close\n');
const stop = setTimeout(() => host.kill('SIGKILL'), 120000);
const code = await ended;
clearTimeout(stop);
for (const r of held) r.destroy();
server.close();
if (args.log) writeFileSync(args.log, err);
rmSync(dir, { recursive: true, force: true });
rows.push(['nothing else is told', said.length === at, said.slice(at).join(', ')]);
const lost = err.split('\n').filter((l) => l.includes('@INSTANCEGONE') || l.includes('@E ')).map((l) => l.slice(0, 400));
rows.push(['the session ends with status 0 and loses no instance', code === '0' && lost.length === 0, `status ${code}; ${JSON.stringify(lost)}`]);
for (const [what, ok, detail] of rows) console.log(`  ${ok ? 'PASS' : 'FAIL'} ${what} (${detail})`);
process.exit(rows.every((r) => r[1]) ? 0 : 1);
