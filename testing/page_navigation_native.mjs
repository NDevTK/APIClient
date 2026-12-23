// The window follows the page: apiclient-host --scripted-window clicks links, a form and buttons of loopback pages on two
// origins and the toolbar's Back and Forward, and each act is made on the page the last one led to, so a page the window
// did not go on to answers none of them. The rows compare the documents the two servers were asked for, in order, with
// what the acts lead to, and a popup the first page opened says what its opener shows meanwhile.
//
//   node testing/page_navigation_native.mjs --host <apiclient-host> --engine <qjs.cwasm> [--log <file>]
"use strict";
import { spawn } from 'node:child_process';
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';

const args = {};
for (let i = 2; i < process.argv.length; i += 2) args[process.argv[i].replace(/^--/, '')] = process.argv[i + 1];
if (!args.host || !args.engine) {
  console.log('usage: node testing/page_navigation_native.mjs --host <apiclient-host> --engine <qjs.cwasm> [--log <file>]');
  process.exit(2);
}

// Each page fills three bands of the window with what a click on them does.
const page = (name, first, second = '', third = '') => `<!doctype html><title>${name}</title>
<style>body { margin: 0 } body > * { position: absolute; left: 0; width: 600px; height: 180px; margin: 0 }
a, form, button { display: block; width: 100%; height: 100% }</style>
<div style="top: 60px">${first}</div><div style="top: 260px">${second}</div><div style="top: 460px">${third}</div>`;
const link = (to) => `<a href="${to}">${to}</a>`;
const run = (js) => `<button onclick="${js}">${js}</button>`;
let far = '';
const PAGES = {
  '/start': () => page('start', link('/two'), run("window.open('/popup')"), '<iframe src=/self></iframe>'),
  // Loads itself again until it has a referrer of its own, and says each one.
  '/self': () => `<!doctype html><script>navigator.sendBeacon('/referrer/' + encodeURIComponent(document.referrer));
if (!document.referrer.endsWith('/self')) location.href = location.href;</script>`,
  // Says whose document its opener shows, as often as that changes.
  '/popup': () => `<!doctype html><title>popup</title><script>let last;
const now = () => { if (opener.closed) return 'closed'; try { return 'open ' + opener.location.pathname; } catch (e) { return e.name; } };
setInterval(() => { const s = now(); if (s !== last) navigator.sendBeacon('/opener/' + encodeURIComponent(last = s)); }, 200);</script>`,
  '/two': () => page('two', link(far + '/far'), run('history.back()'), run("location.replace('/moved')")),
  '/far': () => page('far', '<form method=post action=/posted><input type=hidden name=q value=x><button>send</button></form>'),
  '/posted': () => page('posted', ''),
  '/landed': () => page('landed', ''),
};
const asked = [], openers = [], referrers = [];
const serve = (origin) => new Promise((ready) => {
  const s = createServer((req, res) => {
    const path = new URL(req.url, 'http://x').pathname;
    if (path.startsWith('/opener/')) openers.push(decodeURIComponent(path.slice(8)));
    if (path.startsWith('/referrer/')) referrers.push(decodeURIComponent(path.slice(10)));
    if ((PAGES[path] && path !== '/self') || path === '/moved') asked.push(`${req.method} ${origin}${path}`);
    if (path === '/moved') { res.writeHead(302, { Location: far + '/landed' }); return res.end(); }
    res.writeHead(200, { 'Content-Type': PAGES[path] ? 'text/html' : 'application/json', 'Cache-Control': 'no-store' });
    res.end(PAGES[path] ? PAGES[path]() : '{}');
  });
  s.listen(0, '127.0.0.1', () => ready(s));
});
const near = await serve('near'), other = await serve('far');
far = `http://127.0.0.1:${other.address().port}`;

const click = (x, y) => [`move ${x} ${y}`, 'press', 'release', 'wait 4000'];
const BACK = click(22, 54), FORWARD = click(54, 54), FIRST = click(200, 220), SECOND = click(200, 420), THIRD = click(200, 620);
const STEPS = [
  ['the address given', ['wait 8000'], 'GET near/start'],
  ['a popup', SECOND, 'GET near/popup'],
  ['a link', FIRST, 'GET near/two'],
  ['a link to another origin', FIRST, 'GET far/far'],
  ['a form sent there', FIRST, 'POST far/posted'],
  ['Back to the page of the form', BACK, 'GET far/far'],
  ['Back across the origins', BACK, 'GET near/two'],
  ["the page's own history.back()", SECOND, 'GET near/start'],
  ['Forward', FORWARD, 'GET near/two'],
  ['location.replace, redirected to another origin', THIRD, 'GET near/moved', 'GET far/landed'],
  ['Back past the page replaced', BACK, 'GET near/start'],
  ['the first link again', FIRST, 'GET near/two'],
  ['the other origin again', FIRST, 'GET far/far'],
];
const dir = mkdtempSync(join(tmpdir(), 'page-navigation-')), script = join(dir, 'script');
writeFileSync(script, [...STEPS.flatMap((s) => s[1]), 'close', ''].join('\n'));

const net = join(dirname(args.host), 'apiclient-net-process' + (process.platform === 'win32' ? '.exe' : ''));
const host = spawn(args.host, ['--engine', args.engine, '--net-process', net, '--user-data-dir', join(dir, 'profile'),
                               '--scripted-window', script, '--seed', `http://127.0.0.1:${near.address().port}/start`],
                   { stdio: ['ignore', 'ignore', 'pipe'], env: { ...process.env, NO_PROXY: '127.0.0.1', no_proxy: '127.0.0.1' } });
let err = '';
host.stderr.on('data', (d) => { err += d; });
// A backstop: a session that has not ended by then is stopped, and its status says so.
const stop = setTimeout(() => host.kill('SIGKILL'), 240000);
const code = await new Promise((r) => host.on('close', (c, sig) => r(sig || c)));
clearTimeout(stop);
near.close();
other.close();
if (args.log) writeFileSync(args.log, err);
rmSync(dir, { recursive: true, force: true });

// The first page was shown three times.
const own = `http://127.0.0.1:${near.address().port}`;
const lost = err.split('\n').filter((l) => l.includes('@INSTANCEGONE') || l.includes('@E ')).map((l) => l.slice(0, 400));
const rows = [];
let at = 0;
for (const [what, , ...documents] of STEPS) {
  const got = asked.slice(at, at += documents.length);
  rows.push([`${what} loads ${documents.join(', then ')}`, got.join() === documents.join(), `asked for ${got.join(', ') || 'nothing'}`]);
}
rows.push(['nothing else is loaded', asked.length === at, asked.slice(at).join(', ')]);
const seen = ['open /start', 'open /two', 'SecurityError'];
rows.push(["the popup's opener is the page's window, whichever document it shows", openers.slice(0, 3).join() === seen.join(),
           openers.join(', ')]);
rows.push(['a document that loads itself again has its own address as its referrer, and stops',
           referrers.join() === Array(3).fill([`${own}/start`, `${own}/self`]).flat().join(), referrers.join(', ')]);
rows.push(['the session ends with status 0 and loses no instance', code === 0 && lost.length === 0, `status ${code}; ${JSON.stringify(lost)}`]);
for (const [what, ok, detail] of rows) console.log(`  ${ok ? 'PASS' : 'FAIL'} ${what} (${detail})`);
process.exit(rows.every((r) => r[1]) ? 0 : 1);
