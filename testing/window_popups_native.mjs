// The windows of the system that a page opens as popups, and the browser's others: how large each is and where, whose address stands above it, which
// of them has the keys, what a script may do to each and what closes them. A loopback server serves the pages, and apiclient-host has windows
// without a screen, whose script says which one an act is for.
//
//   node testing/window_popups_native.mjs --host <apiclient-host>
//
// What a popup measures and where it stands was asked of Chrome 159.0.8154.112 (renderer/web/src/window_features.rs has its cases).
"use strict";
import { spawn } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { hostArguments, report } from './host_session.mjs';
import { TOP, click } from './window_places.mjs';

const args = hostArguments('window_popups_native.mjs', ['host']);
const nap = (ms) => new Promise((r) => setTimeout(r, ms));

const COMMON = `const says = (...of) => fetch('/told?' + encodeURIComponent(of.join(' ')));
const has = (w) => [w.innerWidth, w.innerHeight, w.outerWidth, w.outerHeight, w.screenX, w.screenY, w.toolbar.visible].join();
const later = (ms) => new Promise((r) => setTimeout(r, ms));`;
/* Each click on the first page does the next of these. */
const DOES = [
  `w = open('/pop', 'pop', 'width=300,height=200,left=40,top=30'); says('at once', has(w))`,
  `w.moveTo(100, 120); says('moved', has(w)); await later(300); says('later', has(w))`,
  `w.resizeTo(400, 300); await later(300); says('later', has(w))`,
  `resizeTo(500, 400); await later(300); says('own', has(window))`,
  `w.focus()`,
  `fetch('/asks').then(() => says('answered')); await later(700); w.moveTo(5, 5); w.focus(); await later(300); says('stays', has(w))`,
  `open('/pop', '_blank', 'popup,noopener,width=5000,height=100,left=9000')`,
];
const PAGES = {
  '/': `<!doctype html><title>First</title><body style="background:#00f"><script>${COMMON} let w; const does = [${DOES.map((of) => `async () => { ${of} }`)}];
    onclick = () => does.shift()(); says('first', document.visibilityState);</script>`,
  '/pop': `<!doctype html><title>Popup</title><body style="background:#0a0"><script>${COMMON} says('pop', has(window), Boolean(opener));
    onresize = () => says('resized', has(window)); onkeydown = (e) => says('key', e.key); onclick = () => open('/tab'); onpagehide = () => navigator.sendBeacon('/told?gone');</script>`,
  '/tab': `<!doctype html><title>Tab</title><script>${COMMON} says('tab', toolbar.visible, Boolean(opener))</script>`,
};

const told = [];
const server = createServer((req, res) => {
  const { pathname, search } = new URL(req.url, 'http://a.test');
  if (pathname === '/told') told.push(decodeURIComponent(search.slice(1)));
  if (pathname === '/asks') return res.writeHead(401, { 'www-authenticate': 'Basic realm="a"' }).end();
  const page = PAGES[pathname];
  res.writeHead(page ? 200 : 204, { 'content-type': 'text/html' });
  res.end(page);
});
await new Promise((r) => server.listen(0, '127.0.0.1', r));
const profile = mkdtempSync(join(tmpdir(), 'window-popups-'));
const env = Object.fromEntries(Object.entries(process.env).filter(([k]) => !/^https?_proxy$/i.test(k)));
const host = spawn(args.host, ['--user-data-dir', profile, '--scripted-window', '-', '--disable-solver', '--seed', `http://127.0.0.1:${server.address().port}/`], { stdio: ['pipe', 'ignore', 'pipe'], env });
let text = '', code = null, last = '';
host.stdin.on('error', () => { /* it ended */ });
host.stderr.on('data', (d) => {
  text += d;
  const lines = (last + d).split('\n');
  last = lines.pop();
  for (const line of lines) if (/^\[window( \d+)?\] @(OPENED|STANDS|CLOSED|RAISED)/.test(line)) told.push(line);
});
const ended = new Promise((r) => host.on('close', (c, sig) => { code = sig ?? String(c); r(); }));

const rows = [];
/** Does these acts and waits until each of `wanted` was told since then. */
async function step(what, acts, wanted) {
  const from = told.length, own = () => told.slice(from);
  for (const act of acts) host.stdin.write(`${act}\n`);
  const holds = () => wanted.every((of) => own().includes(of));
  for (const end = Date.now() + 10000; !holds() && code === null && Date.now() < end;) await nap(50);
  await nap(200);
  rows.push([what, holds(), own().join('; ')]);
}
/** The colours of the window at these places. */
async function seen(what, acts, places, wanted) {
  const file = join(profile, 'picture.ppm');
  for (const act of [...acts, 'drawn', `picture ${file}`]) host.stdin.write(`${act}\n`);
  let bytes = null;
  for (const end = Date.now() + 10000; !bytes && Date.now() < end;) { await nap(100); try { bytes = readFileSync(file); } catch { /* not yet */ } }
  await nap(200);
  bytes = readFileSync(file);
  rmSync(file);
  const [, width, height] = /^P6 (\d+) (\d+) 255\n/.exec(bytes.subarray(0, 30).toString('latin1')).map(Number);
  const pixels = bytes.subarray(bytes.length - width * height * 3);
  const found = [`${width}x${height}`, ...places.map(([x, y]) => pixels.subarray((y * width + x) * 3).subarray(0, 3).toString('hex'))].join(' ');
  rows.push([what, found === wanted, `${found}, and it is to be ${wanted}`]);
}

const page = click(200, TOP + 200);
await step('the first page', [], ['first visible']);
await step('a popup has a window of its own', page, ['[window 2] @OPENED 40 30 300 234', 'at once 300,200,300,234,40,30,false', 'pop 300,200,300,234,40,30,false true']);
await seen('with its page below its address', ['window 2'], [[150, 32], [150, 34], [150, 230]], '300x234 ffffff 00aa00 00aa00');
await step('which has the keys', ['key a KeyA 65 a'], ['key a']);
await step('the page that opened it moves it', ['window 1', ...page], ['[window 2] @STANDS 100 120 300 234', 'later 300,200,300,234,100,120,false']);
await step('and has it be larger', page, ['[window 2] @STANDS 100 120 400 300', 'resized 400,266,400,300,100,120,false', 'later 400,266,400,300,100,120,false']);
await step('but no window with tabs', page, ['own 1400,820,1400,900,0,0,true']);
await step('a window comes to the front', page, ['[window 2] @RAISED']);
await step('and none in front of what the browser asks', page, ['[window] @RAISED', 'stays 400,266,400,300,100,120,false']);
await step('until that is answered', ['key Escape Escape 27'], ['answered']);
await step('one that knows nobody is kept on the screen', page, ['[window 3] @OPENED 0 0 1400 134', 'pop 1400,100,1400,134,0,0,false false']);
await step('a tab that a popup opens stands beside the others', ['window 2', ...click(100, 100)], ['[window] @RAISED', 'tab true true']);
await step('F12 and Ctrl+T are for a popup too', ['down Control ControlLeft 17', 'key t KeyT 84', 'up Control ControlLeft 17'], ['[window] @RAISED']);
await step('its button closes a popup alone', ['close'], ['gone', '[window 2] @CLOSED']);
await step('the first window closes and the session goes on', ['window 1', 'close', 'window 3', 'key b KeyB 66 b'], ['key b']);
await step('the last window ends it', ['close'], ['[window 3] @CLOSED']);
host.stdin.end();
const kill = setTimeout(() => host.kill('SIGKILL'), 20000);
await ended;
clearTimeout(kill);
server.close();
rmSync(profile, { recursive: true, force: true });
report(rows, { text, code });
