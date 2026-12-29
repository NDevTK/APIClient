// What a page has of the zoom that the person gives it by keys and by the wheel, against real Chrome: its sizes, what its frames have, where it is
// scrolled, the events in their order, and which site has it again. Chrome has its keys by X11 and apiclient-host by a window without a screen.
//
//   node testing/window_zoom_native.mjs --chrome <binary> [--host <apiclient-host>] [--log <file>]
"use strict";
import { spawn } from 'node:child_process';
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { chromeWindow } from './chrome_window.mjs';
import { hostArguments, killsLate, report } from './host_session.mjs';
import { TOP, command } from './window_places.mjs';

const args = hostArguments('window_zoom_native.mjs', ['chrome'], ' [--host <apiclient-host>] [--log <file>]');
const nap = (ms) => new Promise((r) => setTimeout(r, ms));
const SIZE = [800, 520];
/* How far a tick turns the wheel: three lines on Windows, where nobody set it otherwise. */
const TICK = process.platform === 'win32' ? 100 : 120;

/* Each step is a click or a turn of the wheel at a place of the window, by a tick, or a key, each with Ctrl or without. */
const KEYS = { '=': [21, 'Equal', 187], '-': [20, 'Minus', 189], 0: [19, 'Digit0', 48] };
const STEPS = [
  ['a click', { at: [400, 300], does: 'click' }],
  ['the wheel', { at: [400, 300], does: 'wheel', by: 1 }],
  ['larger', { key: '=' }],
  ['a click there', { at: [400, 300], does: 'click' }],
  ['the wheel there', { at: [400, 300], does: 'wheel', by: 1 }],
  ['larger again', { key: '=' }],
  ['and again by the wheel', { at: [410, 300], does: 'wheel', by: -1, ctrl: true }],
  ['a wheel that the page has', { at: [30, 170], does: 'wheel', by: -1, ctrl: true }],
  ['over the frame', { at: [250, 170], does: 'wheel', by: -1, ctrl: true }],
  ['smaller by the wheel', { at: [410, 300], does: 'wheel', by: 1, ctrl: true }],
  ['another site', { at: [20, 20], does: 'click' }],
  ['smaller', { key: '-' }],
  ['back at the first', { at: [20, 20], does: 'click' }],
  ['as it is by itself', { key: 0 }],
];

let log = [];
const INNER = `<!doctype html><body style="margin:0;height:900px"><script>
const says = (...of) => parent.postMessage(of.join(" "), "*"), facts = () => [innerWidth, innerHeight, devicePixelRatio.toFixed(3)].join();
addEventListener("resize", () => says("resize", facts())); addEventListener("load", () => says("loads", facts()));
addEventListener("wheel", (e) => says("wheel", e.clientX, e.deltaY.toFixed(2), e.ctrlKey), { passive: true });
</script>`;
const PAGE = (host, port) => `<!doctype html><title>${host}</title><style>body { margin: 0; height: 3000px; font: 16px/20px monospace }
a { position: fixed; left: 0; top: 0 }
#keeps { position: fixed; left: 10px; top: 60px; width: 100px; height: 60px; border: 1px solid; background: red }
iframe { position: fixed; left: 150px; top: 60px; width: 200px; height: 80px; border: 1px solid }</style>
<a href="http://${host === 'a.test' ? 'b' : 'a'}.test:${port}/" style="display:block;width:120px;height:40px">to the other</a><div id="keeps"></div><iframe src="http://c.test:${port}/inner"></iframe><script>
let count = 0; const notes = (...of) => fetch("/note?" + encodeURIComponent(JSON.stringify([count++, of.join(" ")])), { keepalive: true });
const facts = () => { const { x, width } = keeps.getBoundingClientRect(); return [devicePixelRatio.toFixed(3), innerWidth, innerHeight, visualViewport.width.toFixed(2), scrollY.toFixed(2), x, width.toFixed(2),
  getComputedStyle(keeps).borderTopWidth, matchMedia("(width >= 700px)").matches].join(); };
addEventListener("load", () => notes("loads", facts())); addEventListener("resize", () => notes("resize", facts()));
matchMedia("(resolution: 1dppx)").onchange = (e) => notes("resolution", e.matches); matchMedia("(width >= 700px)").onchange = (e) => notes("width", e.matches);
new ResizeObserver(([{ contentRect, devicePixelContentBoxSize: [size] }]) => notes("sees", contentRect.width.toFixed(2), size.inlineSize, size.blockSize)).observe(keeps, { box: "device-pixel-content-box" });
addEventListener("scroll", () => notes("scroll", scrollY.toFixed(2)));
for (const kind of ["mousedown", "wheel"]) addEventListener(kind, (e) => { if (e.target === keeps) e.preventDefault(); notes(kind, e.clientX, e.clientY, e.pageY, e.screenX > 0, (e.deltaY ?? 0).toFixed(2), e.ctrlKey); }, { passive: false });
addEventListener("message", (e) => notes("frame", e.data));
</script>`;
const server = createServer((req, res) => {
  const [path, query] = req.url.split('?');
  if (path === '/note') { log.push(JSON.parse(decodeURIComponent(query))); return res.end(); }
  const [host, port] = req.headers.host.split(':');
  res.writeHead(200, { 'content-type': 'text/html' });
  res.end(path === '/inner' ? INNER : PAGE(host, port));
});
await new Promise((r) => server.listen(0, '127.0.0.1', r));
const seed = `http://a.test:${server.address().port}/`;

/* What each step had the page say. The frame is another process, and speaks between the page's own words at any time. */
async function goes(does) {
  const all = new Map([['at first', []]]);
  const heard = () => {
    const [frame, page] = [true, false].map((is) => log.sort((a, b) => a[0] - b[0]).map(([, of]) => of).filter((of) => of.startsWith('frame') === is));
    log = [];
    // Chrome gives a document its site's zoom once that is there, and has it hear of that.
    if (page.some((of) => of.startsWith('loads'))) return page.filter((of) => /^(loads|mousedown)/.test(of));
    // The frame has its zoom before its size, or both at once.
    return [...page, ...frame.filter((of, i) => !of.startsWith('frame resize') || !frame[i + 1]?.startsWith('frame resize'))];
  };
  await nap(2000);
  all.set('at first', heard());
  for (const [name, act] of STEPS) {
    await does(act);
    await nap(1200);
    all.set(name, heard());
  }
  return all;
}

const c = await chromeWindow(args.chrome, SIZE, ['--disable-features=HttpsUpgrades,BackForwardCache']);
log = [];
await c.send('Page.navigate', { url: seed });
const chrome = await goes(async ({ at, does, by, key, ctrl }) => {
  if (at) await c.pointer.move(c.corner[0] + at[0], c.corner[1] + at[1]);
  await nap(100);
  if (ctrl || key !== undefined) await c.pointer.key(37, true);
  await nap(30);
  const [code] = KEYS[key] ?? [], button = does === 'click' ? 1 : by > 0 ? 5 : 4;
  for (const down of [true, false]) await (code ? c.pointer.key(code, down) : c.pointer.button(button, down));
  await nap(100);
  await c.pointer.key(37, false);
});
await c.stop();
if (!args.host) { for (const [name, of] of chrome) console.log(name, '\n   ', of.join('\n    ')); process.exit(); }

log = [];
const profile = mkdtempSync(join(tmpdir(), 'window-zoom-'));
const env = Object.fromEntries(Object.entries(process.env).filter(([k]) => !/^https?_proxy$/i.test(k)));
const host = spawn(args.host, ['--user-data-dir', profile, '--host-resolver-rules', 'MAP * 127.0.0.1', '--disable-solver', '--scripted-window', '-', `--window-size=${SIZE[0]},${SIZE[1] + TOP}`, '--seed', seed], { stdio: ['pipe', 'ignore', 'pipe'], env });
let text = '';
host.stderr.on('data', (d) => { text += d; });
host.stdin.on('error', () => { /* it ended, which `close` reads */ });
const ended = new Promise((r) => host.on('close', (code, signal) => r(signal ?? String(code))));
const does = (...lines) => host.stdin.write(`${lines.join('\n')}\n`);
const found = await goes(({ at, does: how, by, key, ctrl }) => {
  const [, code, number] = KEYS[key] ?? [], held = ctrl || code;
  const act = code ? [`key ${key} ${code} ${number}`] : how === 'click' ? ['press', 'release'] : [`wheel 0 ${TICK * by}`];
  const all = [...act, 'wait 100'];
  // The wheel makes nothing larger on a Mac, by whichever key.
  does(...at ? [`move ${at[0]} ${TOP + at[1]}`, 'wait 100'] : [], ...held ? command(...all) : all);
});
host.stdin.end();
const kill = killsLate(host, 20000);
const code = await ended;
clearTimeout(kill);
server.closeAllConnections();
server.close();
rmSync(profile, { recursive: true, force: true });
if (args.log) writeFileSync(args.log, text);
const rows = [...chrome].map(([name, of]) => {
  const own = found.get(name), is = JSON.stringify(of) === JSON.stringify(own);
  return [name, is, is ? of.length : `Chrome\n    ${of.join('\n    ')}\n  host\n    ${own.join('\n    ')}`];
});
report(rows, { code, text });
