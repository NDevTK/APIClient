// What a person sees of frames whose documents are of other origins, and what the pointer does in them, against real Chrome's. One loopback
// server serves a page by the name a.test with frames of b.test and c.test: in a round box, half seen, one that scrolls, one in a list that
// scrolls, one inside of another, one that stands still over the page, one on a dark ground, some that are turned or scaled and one in a card
// that fades. The pointer moves, presses and turns the wheel over them, and the window's pixels behind each act are compared with those of
// Chrome, and the events that each document heard. A press in a frame has it hear of the pointer beyond its edges until the release.
// `--pictures <dir>` keeps the two pictures of each step that differs, as PPM files.
//
//   node testing/frame_pictures_native.mjs --chrome <binary> --host <apiclient-host> [--pictures <dir>]
"use strict";
import { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { inflateSync } from 'node:zlib';
import { chromeWindow } from './chrome_window.mjs';
import { hostArguments, hostSession, report } from './host_session.mjs';
import { TOP } from './window_places.mjs';

const args = hostArguments('frame_pictures_native.mjs', ['chrome', 'host'], ' [--pictures <dir>]');
const SIZE = [800, 520];
/* How far Chrome 159 scrolls by one notch of the wheel. */
const NOTCH = 120;

const NOTES = `<style>:root { user-select: none }</style><script>const noted = [];
for (const kind of ["pointerover", "pointerenter", "pointermove", "pointerout", "pointerleave", "pointerdown", "pointerup", "mousemove", "click", "wheel", "scroll"])
  addEventListener(kind, (e) => { noted.push([kind, e.target === document ? "document" : e.target.id || e.target.localName, ...(kind === "scroll" ? [] : [e.clientX, e.clientY, e.movementX, e.movementY, e.button, e.buttons, e.detail, ...(kind === "wheel" ? [e.deltaX, e.deltaY] : [])]), navigator.userActivation.hasBeenActive].join()); }, { capture: true, passive: false });
addEventListener("keyup", (e) => { if (e.key === "q") top.postMessage("say", "*"); });
addEventListener("message", ({ data }) => { if (data === "say") { for (const f of document.querySelectorAll("iframe")) f.contentWindow.postMessage("say", "*");
  fetch("http://a.test:PORT/said", { method: "POST", mode: "no-cors", body: JSON.stringify([location.pathname + location.hash, noted]) }); } });</script>`;
const boxes = (...colors) => colors.map((of, i) => `<div id=r${i} style="height:40px;background:${of}"></div>`).join('');
const frame = (host, name, style, more = '') => `<iframe src="http://${host}.test:PORT/${name}" style="${style}" ${more}></iframe>`;
const PAGES = {
  page: `<!doctype html><title>frames</title><style>body { margin: 0; height: 2200px; background: linear-gradient(#fff, #8af) } iframe { border: 0; display: block; position: absolute; width: 160px; height: 100px }
#list { position: absolute; left: 20px; top: 280px; width: 180px; height: 120px; overflow: auto; background: #eee }</style><body>${NOTES}
${frame('b', 'plain#1', 'left:20px;top:20px')}
<div style="position:absolute;left:200px;top:20px;width:150px;height:90px;border-radius:30px;overflow:hidden">${frame('b', 'plain#2', 'left:0;top:0')}</div>
${frame('c', 'plain#3', 'left:380px;top:20px;opacity:0.4')}
${frame('c', 'tall', 'left:560px;top:20px;width:200px;height:200px')}
${frame('b', 'around', 'left:20px;top:140px;width:240px;height:120px;border:3px solid #c00')}
<div id=list><div style="height:60px"></div>${frame('c', 'plain#4', 'position:relative;margin-left:10px;height:250px')}<div style="height:300px"></div></div>
<div style="color-scheme:dark">${frame('b', 'bare', 'left:280px;top:140px;height:230px')}</div>
${frame('b', 'bare#2', 'left:460px;top:260px')}
${frame('c', 'quiet', 'left:640px;top:560px;width:140px;height:200px')}
${frame('c', 'plain#5', 'position:fixed;left:460px;top:400px')}
<div style="position:absolute;left:240px;top:60px;width:300px;height:20px;background:#0a0"></div>
${frame('b', 'quiet', 'left:470px;top:140px;width:80px;height:40px', 'scrolling=no marginwidth=0 marginheight=10')}
${frame('b', 'plain#6', 'left:20px;top:900px')}
${frame('b', 'flat', 'left:230px;top:1230px;width:75px;height:45px;transform:scale(2);transform-origin:0 0')}
${frame('c', 'turned', 'left:600px;top:1270px;width:160px;height:120px;transform:rotate(90deg) scale(.5);opacity:.6')}
<div style="position:absolute;left:480px;top:1400px;opacity:.5"><div style="width:120px;height:60px;background:#c06"></div>${frame('c', 'quiet', 'left:40px;top:20px;width:120px;height:80px')}<div style="position:absolute;left:100px;top:40px;width:30px;height:90px;background:#060"></div></div>
<div style="position:absolute;left:230px;top:1350px;transform:scale(1.25);transform-origin:0 0">${frame('c', 'long', 'left:0;top:0;width:160px;height:100px')}</div>
<div style="position:absolute;left:470px;top:1540px;width:200px;height:110px;border-radius:20px;overflow:hidden;transform:rotate(90deg)">${frame('b', 'about', 'left:0;top:0;width:240px;height:120px')}</div>`,
  plain: `<!doctype html><body style="margin:0">${NOTES}${boxes('#fc0', 'rgb(0 0 200 / .5)')}<style>div:hover { background: #f0f !important }</style><p id=t style="margin:0;font:16px sans-serif">Some text</p><script>r0.onclick = () => { r0.style.background = "#000"; }; if (location.hash === "#8") t.remove();</script>`,
  quiet: '<!doctype html><style>body { background: #cdf }</style><body><div style="width:50px;height:50px;background:#06c"></div>',
  turned: `<!doctype html><body style="margin:0">${boxes('#fc0', '#00c', '#0c0')}`,
  flat: `<!doctype html><body style="margin:0;background:#fc8">${NOTES}`,
  long: `<!doctype html><style>html { scrollbar-width: none }</style><body style="margin:0">${NOTES}${boxes('#111', '#333', '#555', '#777', '#999', '#bbb', '#ddd', '#fff', '#c00')}`,
  bare: `<!doctype html><body style="margin:0">${NOTES}<div style="width:50px;height:50px;background:#080"></div>`,
  tall: `<!doctype html><body style="margin:0">${NOTES}${boxes('#111', '#333', '#555', '#777', '#999', '#bbb', '#ddd', '#fff', '#c00')}`,
  around: `<!doctype html><body style="margin:0;background:#cfc">${NOTES}<iframe src="http://c.test:PORT/plain#7" style="position:absolute;left:60px;top:20px;width:150px;height:70px;border:0"></iframe>`,
};
/* Without its text, which is on its side there: see the residual in renderer/paint/src/glyphs.rs. And in no round corner: that of `Embeds::draw_one`. */
PAGES.about = PAGES.around.replace('plain#7', 'plain#8').replace('top:20px;width:150px;height:70px', 'top:0;width:110px;height:110px');
/* What the person does before each picture. */
const STEPS = [
  ['as it is', []],
  ['over a frame', ['move 40 30', 'move 60 35']],
  ['a click in it', ['press', 'release']],
  ['over the one inside', ['move 100 180']],
  ['a click there', ['press', 'release']],
  ['the first again', ['move 50 45']],
  ['a press in it', ['press']],
  ['held, and out of it', ['move 300 300', 'move 310 290']],
  ['let go there', ['release']],
  ['and on', ['move 320 280']],
  ['one inside, held and out', ['move 110 185', 'press', 'move 220 430', 'release', 'move 225 435']],
  ['held in the page, and over a frame', ['move 700 480', 'press', 'move 60 45', 'move 70 50', 'release', 'move 75 50']],
  ['and back', ['move 110 185']],
  ['beside it', ['move 700 480']],
  ['the frame scrolls', ['move 600 60', 'wheel 0 120']],
  ['to its end', ['wheel 0 120']],
  ['then the page', ['wheel 0 120']],
  ['a frame that does not scroll', ['move 400 60', 'wheel 0 120']],
  ['a list', ['move 60 100', 'wheel 0 120']],
  ['one that hears nothing', ['move 700 350', 'wheel 0 120']],
  ['to the last frame', ['move 215 480', 'wheel 0 600']],
  ['a click in what stands still', ['move 500 420', 'press', 'release']],
  ['to those that are turned', ['move 700 20', 'wheel 0 240']],
  ['one that is larger', ['move 260 60', 'press', 'release']],
  ['one that is larger and scrolls', ['move 300 200', 'wheel 0 120']],
  ['one that stands on its side', ['move 575 325', 'press', 'release']],
  ['one inside of it', ['move 575 395', 'press', 'release']],
  ['held, and out of both', ['press', 'move 400 470', 'release', 'move 405 475']],
];

let said = new Map(), port;
const server = createServer((req, res) => {
  const body = [];
  req.on('data', (of) => body.push(of)).on('end', () => {
    const name = req.url.slice(1) || 'page';
    if (name === 'said') { const [who, what] = JSON.parse(Buffer.concat(body)); said.set(who, what); return res.end(); }
    if (!(name in PAGES)) { res.writeHead(404); return res.end(); }
    res.writeHead(200, { 'content-type': 'text/html', 'cache-control': 'no-store' });
    return res.end(PAGES[name].replaceAll('PORT', port));
  });
});
await new Promise((r) => server.listen(0, '127.0.0.1', r));
port = String(server.address().port);
const seed = `http://a.test:${port}/`;
const nap = (ms) => new Promise((r) => setTimeout(r, ms));
const until = async (what, ms) => { for (const end = Date.now() + ms; !what() && Date.now() < end;) await nap(100); return what(); };

/* PNG §9 Filtering: the pixels of an image of 8 bits to a channel, three bytes each. */
function pixels(png) {
  const at = png.readUInt32BE(16), rows = png.readUInt32BE(20), depth = { 2: 3, 6: 4 }[png[25]], parts = [];
  for (let i = 8; i < png.length; i += 12 + png.readUInt32BE(i)) if (png.toString('latin1', i + 4, i + 8) === 'IDAT') parts.push(png.subarray(i + 8, i + 8 + png.readUInt32BE(i)));
  const raw = inflateSync(Buffer.concat(parts)), wide = at * depth, all = Buffer.alloc(wide * rows), out = Buffer.alloc(at * rows * 3);
  for (let y = 0; y < rows; y++) {
    const kind = raw[y * (wide + 1)];
    for (let x = 0; x < wide; x++) {
      const a = x >= depth ? all[y * wide + x - depth] : 0, b = y ? all[(y - 1) * wide + x] : 0, c = x >= depth && y ? all[(y - 1) * wide + x - depth] : 0;
      const p = a + b - c, near = [a, b, c].reduce((one, of) => (Math.abs(p - of) < Math.abs(p - one) ? of : one));
      all[y * wide + x] = raw[y * (wide + 1) + 1 + x] + [0, a, b, (a + b) >> 1, near][kind];
    }
    for (let x = 0; x < at; x++) for (let i = 0; i < 3; i++) out[(y * at + x) * 3 + i] = all[y * wide + x * depth + i];
  }
  return out;
}

const { send, pointer, corner, stop } = await chromeWindow(args.chrome, SIZE);
await pointer.move(0, 0);
await send('Page.navigate', { url: seed });
await nap(3000);
const chrome = new Map();
for (const [name, acts] of STEPS) {
  for (const act of acts) {
    const [kind, a, b] = act.split(' ');
    if (kind === 'move') await pointer.move(Number(a) + corner[0], Number(b) + corner[1]);
    if (kind === 'press' || kind === 'release') await pointer.button(1, kind === 'press');
    // A turn of the wheel of so many notches, each of which is a press of a button.
    if (kind === 'wheel') for (let i = 0; i < Number(b) / NOTCH; i++) { await pointer.button(5, true); await pointer.button(5, false); await nap(50); }
    await nap(300);
  }
  await nap(700);
  chrome.set(name, pixels(Buffer.from((await send('Page.captureScreenshot', { format: 'png' })).data, 'base64')));
}
const DOCUMENTS = ['/', '/tall', '/around', '/bare', '/bare#2', '/flat', '/long', '/about', '/plain#8', ...[1, 2, 3, 4, 5, 6, 7].map((n) => `/plain#${n}`)];
const ended = () => said.size === DOCUMENTS.length;
for (const type of ['keyDown', 'keyUp']) await send('Input.dispatchKeyEvent', { type, key: 'q', code: 'KeyQ', windowsVirtualKeyCode: 81 });
await until(ended, 20000);
const chromes = said;
await stop();

said = new Map();
const dir = mkdtempSync(join(tmpdir(), 'frame-pictures-')), script = join(dir, 'script'), file = (i) => join(dir, `${i}.ppm`);
const moved = (act) => {
  const [kind, x, y] = act.split(' ');
  if (kind === 'wheel') return Array(Number(y) / NOTCH).fill(['wheel 0 ' + NOTCH, 'wait 50']).flat();
  return [kind === 'move' ? `move ${x} ${Number(y) + TOP}` : act];
};
const lines = STEPS.flatMap(([, acts], i) => [...acts.flatMap((act) => [...moved(act), 'wait 300']), 'wait 1200', `picture ${file(i)}`]);
writeFileSync(script, ['wait 500', 'key F12 F12 123', 'wait 8000', ...lines, 'key q KeyQ 81 q', 'wait 60000'].join('\n') + '\n');
const last = await hostSession(args, seed, { done: ended, ms: 90000, extra: ['--scripted-window', script, `--window-size=${SIZE[0]},${SIZE[1] + TOP}`] });
server.close();

const rows = [];
for (const [i, [name]] of STEPS.entries()) {
  if (!existsSync(file(i))) { rows.push([name, false, 'no picture']); continue; }
  const bytes = readFileSync(file(i)), head = /^P6\s(\d+)\s(\d+)\s255\s/.exec(bytes.subarray(0, 40).toString('latin1'));
  const own = bytes.subarray(head[0].length + SIZE[0] * TOP * 3), want = chrome.get(name);
  // The arrows of the window's own scroll bar differ by so little.
  let differs = 0, most = 0, first = null;
  for (let p = 0; p < SIZE[0] * SIZE[1]; p++) {
    const by = Math.max(...[0, 1, 2].map((k) => Math.abs(own[p * 3 + k] - want[p * 3 + k])));
    if (by > 5) { differs++; first ??= [p % SIZE[0], Math.floor(p / SIZE[0])]; }
    most = Math.max(most, by);
  }
  rows.push([name, differs === 0, `${differs} pixels differ, by at most ${most}${first ? `, first at ${first}` : ''}`]);
  if (differs && args.pictures) for (const [who, of] of [['chrome', want], ['host', own]]) writeFileSync(join(args.pictures, `${i}-${who}.ppm`), Buffer.concat([Buffer.from(`P6\n${SIZE.join(' ')}\n255\n`), of]));
}
rmSync(dir, { recursive: true, force: true });
for (const name of DOCUMENTS) {
  const [want, got] = [chromes, said].map((of) => of.get(name) ?? []);
  const at = want.findIndex((of, i) => of !== got[i]), differs = at < 0 && want.length === got.length ? null : Math.max(at, 0);
  rows.push([`what ${name} heard`, chromes.has(name) && differs === null, differs === null ? `${want.length} events` : `from ${differs}: Chrome ${chromes.has(name) ? want.slice(differs, differs + 6).join(' ') : 'did not say'}; host ${got.slice(differs, differs + 6).join(' ')}`]);
}
if (args.pictures) writeFileSync(join(args.pictures, 'heard.json'), JSON.stringify([[...chromes], [...said]]));
report(rows, last);
