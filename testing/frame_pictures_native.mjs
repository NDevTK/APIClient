// What a person sees of frames whose documents are of other origins, and what the pointer does in them, against real Chrome's. One loopback
// server serves a page by the name a.test with frames of b.test and c.test: in a round box, half seen, one that scrolls, one in a list that
// scrolls, one inside of another, one that stands still over the page, one on a dark ground, some that are turned or scaled and one in a card
// that fades. The pointer moves, presses and turns the wheel over them, and the window's pixels behind each act are compared with those of
// Chrome, and the events that each document heard. A press in a frame has it hear of the pointer beyond its edges until the release.
// Behind the acts of a step, which it gets at once, this browser has some seconds for the documents to hear what those of Chrome heard of it, and for the picture: one that is slow is
// late, and one that loses an event says which.
// `--pictures <dir>` keeps the two pictures of each step that differs, as PPM files.
//
//   node testing/frame_pictures_native.mjs --chrome <binary> --host <apiclient-host> [--pictures <dir>]
"use strict";
import { writeFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { join } from 'node:path';
import { inflateSync } from 'node:zlib';
import { chromeWindow } from './chrome_window.mjs';
import { hostArguments } from './host_session.mjs';
import { scripted } from './scripted_windows.mjs';
import { TOP } from './window_places.mjs';

const args = hostArguments('frame_pictures_native.mjs', ['chrome', 'host'], ' [--pictures <dir>]');
const SIZE = [800, 520];
/* How far Chrome 159 scrolls by one notch of the wheel. */
const NOTCH = 120;

const NOTES = `<style>:root { user-select: none }</style><script>let count = 0;
const tells = (what) => fetch("http://a.test:PORT/told?" + encodeURIComponent([location.pathname + location.hash, count++, what].join(" ")), { mode: "no-cors" });
for (const kind of ["pointerover", "pointerenter", "pointermove", "pointerout", "pointerleave", "pointerdown", "pointerup", "mousemove", "click", "wheel", "scroll"])
  addEventListener(kind, (e) => { tells([kind, e.target === document ? "document" : e.target.id || e.target.localName, ...(kind === "scroll" ? [] : [e.clientX, e.clientY, e.movementX, e.movementY, e.button, e.buttons, e.detail, ...(kind === "wheel" ? [e.deltaX, e.deltaY] : [])]), navigator.userActivation.hasBeenActive].join()); }, { capture: true, passive: false });
addEventListener("load", () => tells("loads"));</script>`;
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

/* The pages of either browser, but for what they tell, which each has its own server for. */
function answer(path, res) {
  const name = path.slice(1) || 'page', port = res.req.headers.host.split(':')[1];
  if (!(name in PAGES)) { res.writeHead(404); return res.end(); }
  res.writeHead(200, { 'content-type': 'text/html', 'cache-control': 'no-store' });
  return res.end(PAGES[name].replaceAll('PORT', port));
}
const nap = (ms) => new Promise((r) => setTimeout(r, ms));
const DOCUMENTS = ['/', '/tall', '/around', '/bare', '/bare#2', '/flat', '/long', '/about', '/plain#8', ...[1, 2, 3, 4, 5, 6, 7].map((n) => `/plain#${n}`)];
const THERE = DOCUMENTS.map((of) => `${of} 0 loads`);
/* Its single acts, of which each turn of the wheel is as many as it has notches. */
const single = (act) => { const [kind, , y] = act.split(' '); return kind === 'wheel' ? Array(Number(y) / NOTCH).fill('wheel') : [act]; };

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

let told = [], last = 0;
const server = createServer((req, res) => {
  const { pathname, search } = new URL(req.url, 'http://a.test');
  if (pathname !== '/told') return answer(pathname, res);
  told.push(decodeURIComponent(search.slice(1)));
  last = Date.now();
  return res.writeHead(204).end();
});
await new Promise((r) => server.listen(0, '127.0.0.1', r));
/* Until nothing more came for so long. */
const quiet = async (ms) => { const from = Date.now(); while (Date.now() - Math.max(from, last) < ms) await nap(50); };
const { send, pointer, corner, stop } = await chromeWindow(args.chrome, SIZE);
await pointer.move(0, 0);
await send('Page.navigate', { url: `http://a.test:${server.address().port}/` });
for (const end = Date.now() + 30000; !THERE.every((of) => told.includes(of)) && Date.now() < end;) await nap(100);
await quiet(1000);
/* What each act led to, and the picture behind each step. */
const heard = [], pictures = new Map(), all = [...told];
for (const [name, acts] of STEPS) {
  for (const act of acts.flatMap(single)) {
    told = [];
    const [kind, x, y] = act.split(' ');
    if (kind === 'move') await pointer.move(Number(x) + corner[0], Number(y) + corner[1]);
    if (kind === 'press' || kind === 'release') await pointer.button(1, kind === 'press');
    if (kind === 'wheel') { await pointer.button(5, true); await pointer.button(5, false); }
    await quiet(500);
    heard.push(told);
    all.push(...told);
  }
  await nap(300);
  pictures.set(name, pixels(Buffer.from((await send('Page.captureScreenshot', { format: 'png' })).data, 'base64')));
}
await stop();
server.closeAllConnections();
server.close();

/* How far a picture is from Chrome's. The arrows of the window's own scroll bar differ by up to 5. */
function differs(own, want) {
  let count = 0, most = 0, first = null;
  for (let p = 0; p < SIZE[0] * SIZE[1]; p++) {
    const by = Math.max(...[0, 1, 2].map((k) => Math.abs(own[p * 3 + k] - want[p * 3 + k])));
    if (by > 5) { count++; first ??= [p % SIZE[0], Math.floor(p / SIZE[0])]; }
    most = Math.max(most, by);
  }
  return [count, `${count} pixels differ, by at most ${most}${first ? `, first at ${first}` : ''}`];
}
const s = await scripted(args.host, answer, ['--host-resolver-rules', 'MAP * 127.0.0.1', `--window-size=${SIZE[0]},${SIZE[1] + TOP}`], { isSolved: true, name: 'a.test' });
await s.step('the documents are there', ['key F12 F12 123'], THERE);
for (const [name, acts] of STEPS) {
  // As many at once as are not told together: moves within one frame are one, and turns of the wheel scroll once. So what comes behind a press is there
  // before its document has it.
  const parts = [];
  for (const act of acts.flatMap(single)) {
    const kind = act.split(' ')[0], last = parts.at(-1);
    if (!last || kind === 'wheel' || kind === 'move' && last.at(-1).startsWith('move')) parts.push([act]); else last.push(act);
  }
  const at = (act) => { const [kind, x, y] = act.split(' '); return { move: `move ${x} ${Number(y) + TOP}`, wheel: `wheel 0 ${NOTCH}` }[kind] ?? act; };
  for (const part of parts) await s.step(`${name}: ${part.join(', ')}`, part.map(at), part.flatMap(() => heard.shift()));
  const want = pictures.get(name);
  let own, by;
  for (const end = Date.now() + 5000; ;) {
    own = Buffer.from(await s.area(['drawn'], [0, TOP, SIZE[0], SIZE[1] + TOP]), 'hex');
    by = differs(own, want);
    if (by[0] === 0 || Date.now() > end) break;
  }
  s.holds(name, by[0] === 0, by[1]);
  if (by[0] && args.pictures) for (const [who, of] of [['chrome', want], ['host', own]]) writeFileSync(join(args.pictures, `${name}-${who}.ppm`), Buffer.concat([Buffer.from(`P6\n${SIZE.join(' ')}\n255\n`), of]));
}
const own = s.told();
for (const name of DOCUMENTS) {
  // The requests of one document may overtake each other.
  const [want, got] = [all, own].map((of) => of.filter((line) => line.startsWith(`${name} `)).sort((a, b) => a.split(' ')[1] - b.split(' ')[1]));
  const at = want.findIndex((of, i) => of !== got[i]), from = at < 0 && want.length !== got.length ? want.length : at;
  s.holds(`what ${name} heard`, from < 0, from < 0 ? `${want.length} events` : `from ${from}: Chrome ${want.slice(from, from + 6).join(' ')}; host ${got.slice(from, from + 6).join(' ')}`);
}
await s.ends();
