// The lists that selects drop down, the calendars and times of dates and the pickers of colours, against real Chrome's. One loopback server serves a page by the name a.test with selects of several styles and
// one in a frame of b.test. The pointer opens them, goes over them, chooses in them, leaves them and presses beside them, and keys do, and
// the pixels of the screen behind each act are compared with those of Chrome's window with its list over it, and the events that each document
// heard. No list here reaches beyond the window, where Chrome's may go and the host's does not. `--pictures <dir>` keeps the two pictures of
// each step that differs, as PPM files. A `wait` lets the page's own timers come, and `holds` has a key come so many times at once. The suggestions of a `datalist` are a window of Chrome's own, with looks of its own: of these the events
// are compared alone, and Chrome gets the keys from the X server, since those of the DevTools protocol pass by that window.
//
//   node testing/pickers_native.mjs --chrome <binary> --host <apiclient-host> [--pictures <dir>] [--of page|dates|slides|colours|choices|changes|suggestions]
"use strict";
import { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { chromeWindow } from './chrome_window.mjs';
import { hostArguments, hostSession, report } from './host_session.mjs';
import { TOP } from './window_places.mjs';

const args = hostArguments('pickers_native.mjs', ['chrome', 'host'], ' [--pictures <dir>] [--of page|dates|slides|colours|choices|changes|suggestions]');
const rows = [];
const SIZE = [800, 620];
const KEYS = { ArrowDown: 40, ArrowUp: 38, ArrowLeft: 37, ArrowRight: 39, Enter: 13, Escape: 27, Tab: 9, End: 35, Space: 32, F4: 115, t: 84, 1: 49, 3: 51, a: 65, b: 66, Backspace: 8, PageDown: 34, PageUp: 33 };
const TEXTS = { Enter: '\r', Space: ' ', t: 't', q: 'q', 1: '1', 3: '3', a: 'a', b: 'b' };

/* The keycodes of an evdev keyboard, for the suites whose keys Chrome gets from the X server. */
const CODES = { ArrowDown: 116, ArrowUp: 111, Enter: 36, Escape: 9, Tab: 23, a: 38, b: 56, Backspace: 22, PageDown: 117, PageUp: 112, q: 24 };
/* How many pixels may differ, and by how much. The well of a colour is a canvas in Chrome, cut by its round corners as one. */
const FEW = { colours: [40, 60], others: [4, 26] };
const APART = ['suggestions'];
/* The picker of a colour has no pipette here yet, and Chrome's without it is another state of the same resource. */
const FLAGS = ['--disable-features=EyeDropper'];

const NOTES = `<script>const noted = [];
for (const kind of ["pointerdown", "pointerup", "mousedown", "mouseup", "mousemove", "mouseout", "click", "wheel", "keydown", "keypress", "keyup", "input", "change", "focus", "blur"])
  addEventListener(kind, (e) => { const s = e.target.closest?.("select, input"); noted.push([kind, e.target === document ? "document" : e.target.id || e.target.localName, s?.value, s?.matches(":open"), e.key, e.clientX, e.clientY, e.detail, e.button, e.buttons, e.pointerType].join()); }, { capture: true, passive: false });
addEventListener("keyup", (e) => { if (e.key === "q") top.postMessage("say", "*"); });
addEventListener("message", ({ data }) => { if (data === "say") { for (const f of document.querySelectorAll("iframe")) f.contentWindow.postMessage("say", "*");
  fetch("http://a.test:PORT/said", { method: "POST", mode: "no-cors", body: JSON.stringify([location.pathname, noted]) }); } });</script>`;
const PAGES = {
  page: `<!doctype html><title>pickers</title><style>body { margin: 0; font: 16px Arial; background: #eef } select, button, iframe { position: absolute }</style><body>${NOTES}
<select id=a style="left:40px;top:40px"><option>one<option selected>second one that is longer<option disabled>third<optgroup label=group><option>four<option>five</optgroup><hr><option>six</select>
<select id=b style="left:300px;top:40.4px;font:20px serif;width:260px;color:red;background:#eef"><option>one<option style="color:blue;background:yellow">two<option hidden>three<option style="font:italic bold 13px Arial">four</select>
<select id=c style="left:620px;top:40px;border:3px solid green;padding:6px 20px"></select>
<select id=d style="left:560px;top:100px;color-scheme:dark"><option>dark<option>darker</select>
<select id=e style="left:680px;top:100px" dir=rtl><option>right<option>to the left side</select>
<button id=f style="left:40px;top:470px">a button</button>
<iframe src="http://b.test:PORT/inner" style="left:300px;top:200px;width:180px;height:60px;border:2px solid #888"></iframe>
<script>c.innerHTML = Array.from({ length: 40 }, (_, i) => "<option>number " + i).join("");</script>`,
  dates: `<!doctype html><title>dates</title><style>body { margin: 0; font: 16px Arial; background: #eef } input { position: absolute }</style><body>${NOTES}
<input id=a type=date value=2024-02-29 style="left:20px;top:20px"><input id=b type=time value=13:05 style="left:260px;top:20px"><input id=c type=month value=2024-02 min=2023-04 style="left:460px;top:20px">
<input id=d type=datetime-local value=2024-02-29T13:05 style="left:20px;top:60px"><input id=e type=week value=2024-W09 style="left:500px;top:60px;font:20px Arial;padding:4px"><input id=f type=date value=2024-02-10 min=2024-02-05 max=2024-03-20 step=2 style="left:260px;top:100px;color-scheme:dark">`,
  slides: `<!doctype html><title>slides</title><style>body { margin: 0; font: 16px Arial; background: #eef } input { position: absolute }</style><body>${NOTES}
<input id=a type=date value=2024-06-15 min=2020-03-01 max=2030-10-31 style="left:20px;top:20px"><input id=b type=month value=2024-06 min=2020-03 max=2030-10 style="left:460px;top:20px">`,
  colours: `<!doctype html><title>colours</title><style>body { margin: 0; font: 16px Arial; background: #eef } input { position: absolute }</style><body>${NOTES}
<input id=a type=color value=#3366cc style="left:40px;top:40px"><input id=b type=color style="left:140px;top:40px" list=l><input id=c type=color value=#123456 disabled style="left:240px;top:40px">
<input id=d type=color value=#ff0000 style="left:340px;top:40px;color-scheme:dark"><input id=e type=color value=#abcdef style="left:440px;top:40px;width:120px;height:60px;border-radius:9px;padding:0;border:3px solid green">
<datalist id=l><option value=#ff0000><option value=#00ff00><option value=#ffff00><option value=#0000ff><option value=#808080><option value=#c0ffee></datalist>`,
  suggestions: `<!doctype html><title>suggestions</title><style>body { margin: 0; font: 16px Arial; background: #eef } input { position: absolute }</style><body>${NOTES}
<input id=a list=l style="left:40px;top:40px"><input id=b list=l value=b style="left:260px;top:40px;width:80px;font:20px serif"><input id=c type=number list=n style="left:380px;top:40px"><input id=e type=email multiple list=m style="left:40px;top:440px"><input id=f list=l readonly style="left:300px;top:440px">
<datalist id=l><option value=Apple><option value=Banana label="A yellow one"><option value=apricot>stone fruit<option disabled value=Avocado><option value="Black currant"><option value=Cherry label=Cherry><option value=><option value=Blueberry></datalist>
<datalist id=n><option value=1><option value=10 label=ten><option value=25><option value=100></datalist><datalist id=m><option value="a@b.example"><option value="c@d.example"></datalist>`,
  choices: `<!doctype html><title>choices</title><style>body { margin: 0; font: 16px Arial; background: #eef } input { position: absolute }</style><body>${NOTES}
<input id=a type=date value=2024-02-29 list=l style="left:20px;top:20px"><input id=b type=time value=13:05 list=t step=1 style="left:200px;top:20px"><input id=c type=week value=2024-W09 list=w style="left:400px;top:20px;color-scheme:dark">
<input id=d type=date value=2024-02-10 min=2024-02-05 list=l disabled style="left:20px;top:300px"><input id=e type=datetime-local value=2024-02-29T13:05 list=x style="left:560px;top:20px"><input id=f type=month value=2024-02 list=m style="left:400px;top:300px">
<datalist id=l><option value=2024-03-01 label="a day"><option value=2024-05-05><option value=2024-02-30><option value=x><option value=2024-12-24 disabled></datalist><datalist id=t><option value=09:05><option value=11:30:15 label=late><option value=11:30:15.5></datalist>
<datalist id=w><option value=2020-W53 label="a label that is longer"><option value=2024-W03></datalist><datalist id=x></datalist><datalist id=m><option value=2024-03><option value=0999-12></datalist><script>x.innerHTML = Array.from({ length: 30 }, (_, i) => "<option value=2024-03-" + String(i + 1).padStart(2, "0") + "T10:00>").join("");</script>`,
  // What scripts do to an open list, with a font of the page's: each does it a while behind the press that opens it, so that a step has the list as it was before.
  changes: `<!doctype html><title>changes</title><style>@font-face { font-family: own; src: url(/font) } body { margin: 0; font: 16px Arial; background: #eef } select, input { position: absolute }</style><body>${NOTES}
<select id=a style="left:40px;top:40px;width:200px"><option>one<option selected>two<option>three</select><select id=b style="left:300px;top:40px;width:200px"><option>one<option>two<option>three</select>
<select id=c style="left:40px;top:300px;font-family:own;width:240px"><option>in a font<option>of the page</select><select id=d style="left:540px;top:40px"></select><input id=e list=l style="left:400px;top:300px"><datalist id=l></datalist>
<script>d.innerHTML = Array.from({ length: 40 }, (_, i) => "<option>number " + i).join("");
const later = (of, does) => of.addEventListener("pointerdown", () => setTimeout(does, 6500), { once: true });
later(a, () => { a.options[2].text = "three, and more"; a.options[2].style.color = "red"; a.add(new Option("four")); a.add(new Option("five")); });
later(b, () => { b.options[0].remove(); b.style.backgroundColor = "#fed"; });
later(d, () => { d.options[30].text = "another"; d.value = "number 3"; });
setTimeout(() => { l.innerHTML = "<option>first<option>second"; }, 500);</script>`,
  inner: `<!doctype html><body style="margin:0;background:#fed">${NOTES}<select id=g style="left:20px;top:20px;position:absolute"><option>in a frame<option>over what is around it<option>and more</select>`,
};
/* What the person does before each picture. `opens`: until the picker is there, however long that takes. */
const SUITES = { page: [
  ['as it is', []],
  ['a list', ['move 60 50', 'press', 'release', 'opens']],
  ['over an option', ['move 80 120']],
  ['over one that is disabled', ['move 80 150']],
  ['chosen', ['move 80 210', 'press', 'release']],
  ['the same again', ['move 60 50', 'press', 'release', 'opens']],
  ['by the keys', ['key ArrowUp', 'key ArrowUp']],
  ['taken', ['key Enter']],
  ['opened by a key', ['key Space', 'opens']],
  ['left', ['key Escape']],
  ['dragged into', ['press', 'opens', 'move 80 90', 'move 80 100']],
  ['and let go', ['release']],
  ['colours', ['move 400 55', 'press', 'release', 'opens', 'move 400 90']],
  ['a press on the button', ['move 80 480', 'press', 'release', 'opens']],
  ['the button held', ['press']],
  ['a long one', ['release', 'move 700 55', 'press', 'release', 'opens', 'key End']],
  ['turned', ['move 700 150', 'wheel 0 -120']],
  ['a turn elsewhere', ['move 200 300', 'wheel 0 120']],
  ['a dark one', ['move 590 110', 'press', 'release', 'opens']],
  ['from right to left', ['key Escape', 'move 730 110', 'press', 'release', 'opens']],
  ['a letter', ['key t']],
  ['one in a frame', ['key Tab', 'move 340 230', 'press', 'release', 'opens']],
  ['chosen in it', ['move 340 290', 'press', 'release']],
  ['a last press', ['move 200 300', 'press', 'release']],
], dates: [
  ['dates', []],
  ['a field with the focus', ['move 45 30', 'press', 'release']],
  ['written in', ['key 1', 'key 3']],
  ['its calendar', ['move 134 30', 'press', 'release', 'opens']],
  ['over a day', ['move 60 150']],
  ['another by a key', ['key ArrowLeft']],
  // Chrome shows the name of a button beside a pointer that rests on it.
  ['the month before', ['move 180 64', 'press', 'release']],
  ['the years', ['move 60 64', 'press', 'release']],
  ['another year', ['move 100 290', 'press', 'release']],
  ['a month of it', ['move 100 128', 'press', 'release']],
  ['a day of it', ['move 100 200', 'press', 'release']],
  ['a time', ['move 352 32', 'press', 'release', 'opens']],
  ['an hour', ['move 290 140', 'press', 'release']],
  ['the minutes', ['key ArrowRight', 'key ArrowDown', 'key ArrowDown']],
  ['taken by a key', ['key Enter']],
  ['months', ['move 604 30', 'press', 'release', 'opens']],
  ['the last of the year', ['key End']],
  ['over a month', ['move 500 120']],
  ['no month', ['move 500 230', 'press', 'release']],
  ['a week', ['move 683 78', 'press', 'release', 'opens']],
  ['over a week', ['move 600 200']],
  ['taken', ['press', 'release']],
  ['a day and a time', ['move 220 70', 'press', 'release', 'opens']],
  ['with Tab', ['key Tab', 'key Tab', 'key Tab', 'key ArrowUp']],
  ['left with a press', ['move 400 500', 'press', 'release']],
  ['a dark one', ['move 358 110', 'press', 'release', 'opens']],
  ['over a day of it', ['move 340 230']],
  ['left', ['key Escape']],
], slides: [
  // Each step ends where nothing moves any more: a held button turns after 600 ms and then every 300, and the thumb pulls the years to their end.
  ['slides', []],
  ['a calendar', ['move 119 30', 'press', 'release', 'opens']],
  ['a key held', ['holds ArrowRight 150', 'wait 3000']],
  ['and back', ['holds ArrowLeft 150', 'wait 3000']],
  ['a button held', ['move 212 64', 'press', 'wait 750', 'release', 'move 300 500']],
  ['the years', ['move 60 64', 'press', 'release', 'move 300 500']],
  ['the thumb down', ['move 218 300', 'press', 'wait 1500', 'move 300 500']],
  ['and let go', ['release']],
  ['the thumb up', ['move 218 95', 'press', 'wait 1500', 'release', 'move 300 500']],
  ['a month there', ['move 100 260', 'press', 'release', 'move 300 500']],
  ['another year', ['move 60 64', 'press', 'release', 'move 100 252', 'press', 'release', 'move 300 500']],
  ['the days again', ['key Escape']],
  ['left', ['key Escape']],
  // The sign has the focus, and the page the keys.
  ['a key behind it', ['key Escape']],
  ['months', ['move 589 30', 'press', 'release', 'opens']],
  ['pulled', ['move 676 60', 'press', 'wait 1500', 'release', 'move 300 500']],
  ['left without', ['key Escape']],
], colours: [
  ['colours', []],
  ['over a colour', ['move 60 52']],
  ['pressed', ['press']],
  ['its picker', ['release', 'opens']],
  ['a shade', ['move 100 120', 'press']],
  ['dragged', ['move 150 150']],
  ['dragged out of it', ['move 700 20']],
  ['let go', ['release']],
  ['by the keys', ['key ArrowLeft', 'key ArrowUp', 'key ArrowUp']],
  ['a hue', ['move 170 238', 'press', 'release']],
  ['by a key', ['key ArrowRight']],
  ['a field', ['move 95 278', 'press', 'release']],
  ['written in', ['key End', 'key 3']],
  ['the next', ['key Tab']],
  ['written over', ['key 1', 'key 3']],
  ['another way', ['move 150 311', 'press', 'release']],
  ['and another', ['key ArrowDown']],
  ['its digits', ['key Tab', 'key Tab', 'key Tab', 'key a']],
  ['as before', ['key Escape']],
  ['left', ['key Escape']],
  ['swatches', ['move 160 52', 'press', 'release', 'opens']],
  ['over one', ['move 172 104']],
  // Chrome shows the digits of a swatch beside a pointer that rests on it, and beside one that has the focus by a key.
  ['all others', ['move 230 130', 'key ArrowRight', 'key ArrowDown', 'move 172 156', 'press', 'release']],
  ['one of them', ['move 260 90', 'press', 'release', 'key Enter']],
  ['a swatch', ['move 160 52', 'press', 'release', 'opens', 'move 198 104', 'press', 'release']],
  ['a dark one', ['move 360 52', 'press', 'release', 'opens']],
  ['a last press', ['move 200 500', 'press', 'release']],
], choices: [
  ['before any', []],
  ['the days', ['move 133 30', 'press', 'release', 'opens']],
  ['over one', ['move 60 60']],
  ['by a key', ['key ArrowDown']],
  ['and past the last', ['key ArrowDown', 'key ArrowDown']],
  ['the calendar', ['key Enter']],
  ['a day of it', ['key ArrowRight', 'key Enter']],
  ['the times', ['move 322 32', 'press', 'release', 'opens']],
  ['taken', ['move 230 98', 'press', 'release']],
  ['dark weeks', ['move 533 30', 'press', 'release', 'opens']],
  ['the first', ['key ArrowDown']],
  // Chrome shows what the sign is for beside a pointer that rests on it.
  ['taken by a key', ['key Enter', 'move 300 450']],
  ['one that is off', ['move 133 310', 'press', 'release']],
  ['months', ['move 541 310', 'press', 'release', 'opens']],
  ['the last by a key', ['key ArrowUp']],
  ['left', ['key Escape', 'move 300 450']],
  ['many', ['move 757 30', 'press', 'release', 'opens']],
  ['the next page', ['key PageDown']],
  ['and back', ['key PageUp']],
  ['turned', ['move 600 200', 'wheel 0 120']],
  ['beside it', ['move 300 500', 'press', 'release']],
], changes: [
  ['before any', []],
  ['a list in a font of the page', ['move 60 310', 'press', 'release', 'opens']],
  ['a field whose list has its options late', ['key Escape', 'move 450 310']],
  ['a list', ['move 60 50', 'press', 'release', 'opens', 'move 80 95']],
  ['with more options', ['wait 6000']],
  ['one of those', ['move 80 170', 'press', 'release']],
  ['another', ['move 320 50', 'press', 'release', 'opens']],
  ['the third by keys', ['key ArrowDown', 'key ArrowDown']],
  ['without the first', ['wait 6000']],
  ['what is chosen then', ['key ArrowUp', 'key Enter']],
  ['a long one', ['move 560 50', 'press', 'release', 'opens', 'key End']],
  ['one of it changes', ['wait 6000']],
  ['left', ['key Escape']],
], suggestions: [
  ['suggestions', []],
  ['a field', ['move 100 50', 'press', 'release']],
  ['the second', ['key ArrowDown', 'key ArrowDown']],
  ['taken', ['key Enter']],
  ['opened by a key', ['key ArrowDown']],
  ['left', ['key Escape']],
  ['written in', ['key Backspace', 'key Backspace', 'key Backspace', 'key Backspace', 'key Backspace']],
  ['the last', ['key ArrowUp']],
  ['taken by Tab', ['key Tab']],
  ['one by the pointer', ['key Tab', 'key Tab', 'move 100 50', 'press', 'release', 'key Backspace', 'move 150 90']],
  ['chosen', ['press', 'release']],
  ['by its label', ['move 300 50', 'press', 'release', 'key Backspace', 'key a']],
  ['pages', ['key PageDown', 'key PageUp']],
  ['pressed beside it', ['move 300 400', 'press', 'release']],
  ['a number', ['move 420 50', 'press', 'release', 'key ArrowDown', 'key ArrowDown', 'key Enter']],
  ['addresses', ['move 100 450', 'press', 'release', 'key ArrowUp', 'key Enter']],
  ['one that is locked', ['move 340 450', 'press', 'release', 'key ArrowDown']],
] };

let said = new Map(), port;
const server = createServer((req, res) => {
  const body = [];
  req.on('data', (of) => body.push(of)).on('end', () => {
    const name = req.url.slice(1) || 'page';
    if (name === 'said') { const [who, what] = JSON.parse(Buffer.concat(body)); said.set(who, what); return res.end(); }
    if (name === 'font') { res.writeHead(200, { 'content-type': 'font/ttf' }); return res.end(readFileSync(new URL('../host/src/lettering/dejavu_sans_mono.ttf', import.meta.url))); }
    if (!(name in PAGES)) { res.writeHead(404); return res.end(); }
    res.writeHead(200, { 'content-type': 'text/html', 'cache-control': 'no-store' });
    return res.end(PAGES[name].replaceAll('PORT', port));
  });
});
await new Promise((r) => server.listen(0, '127.0.0.1', r));
port = String(server.address().port);
const nap = (ms) => new Promise((r) => setTimeout(r, ms));

const codeOf = (key) => key.length > 1 ? key : /\d/.test(key) ? `Digit${key}` : `Key${key.toUpperCase()}`;
let last;

for (const [page, steps] of Object.entries(SUITES).filter(([page]) => !args.of || args.of === page)) {
const seed = `http://a.test:${port}/${page}`;
const documents = page === 'page' ? ['/page', '/inner'] : [`/${page}`];
const ended = () => said.size === documents.length;
const opener = (acts) => Math.max(0, acts.lastIndexOf('press', acts.indexOf('opens')), acts.indexOf('key Space'));
const isApart = APART.includes(page);
const asksChrome = async () => {
said = new Map();
const { send, pointer, corner, stop } = await chromeWindow(args.chrome, SIZE, FLAGS);
const key = async (name, held = 40) => {
  if (isApart) { for (const isDown of [true, false]) { await pointer.key(CODES[name], isDown); await nap(40); } return; }
  const typed = { key: name === 'Space' ? ' ' : name, code: codeOf(name), windowsVirtualKeyCode: KEYS[name] ?? 81 };
  await send('Input.dispatchKeyEvent', { type: TEXTS[name] ? 'keyDown' : 'rawKeyDown', ...typed, text: TEXTS[name] });
  await nap(held);
  await send('Input.dispatchKeyEvent', { type: 'keyUp', ...typed });
};
await pointer.move(0, 0);
await send('Page.navigate', { url: seed });
await nap(3000);
const chrome = new Map();
// Of each step that opens a picker, a place that only the picker covers: the one farthest from the pointer.
const covered = new Map();
let since = 0;
const opens = async (before, [x, y]) => {
  for (const end = Date.now() + 10000; Date.now() < end; await nap(100)) {
    const now = await pointer.picture(...corner, ...SIZE), all = [];
    for (let p = SIZE[0] * 8; p < SIZE[0] * SIZE[1]; p++) if ([0, 1, 2].some((k) => Math.abs(now[p * 3 + k] - before[p * 3 + k]) > 14)) all.push([p % SIZE[0], Math.floor(p / SIZE[0])]);
    // A field with the focus has a ring, which is less.
    if (all.length > 3000) return [...all.reduce((a, b) => Math.hypot(b[0] - x, b[1] - y) > Math.hypot(a[0] - x, a[1] - y) ? b : a), Date.now() - since];
  }
  return null;
};
let at = [0, 0];
for (const [name, acts] of steps) {
  let before = null;
  for (const [i, act] of acts.entries()) {
    if (acts.includes('opens') && i === opener(acts)) before = await pointer.picture(...corner, ...SIZE);
    const [kind, a, b] = act.split(' ');
    if (kind === 'opens') { covered.set(name, await opens(before, at)); continue; }
    if (kind === 'move') at = [Number(a), Number(b)];
    since = Date.now();
    if (kind === 'move') await pointer.move(Number(a) + corner[0], Number(b) + corner[1]);
    if (kind === 'press' || kind === 'release') await pointer.button(1, kind === 'press');
    if (kind === 'wheel') { const of = Number(b) < 0 ? 4 : 5; await pointer.button(of, true); await pointer.button(of, false); }
    if (kind === 'key') await key(a);
    if (kind === 'holds') for (let i = 0; i < Number(b); i++) { await key(a, 0); }
    if (kind === 'wait') await nap(Number(a));
    await nap(300);
  }
  await nap(700);
  // Of a caret that blinks, with it and without.
  const both = [await pointer.picture(...corner, ...SIZE)];
  await nap(500);
  both.push(await pointer.picture(...corner, ...SIZE));
  chrome.set(name, both);
}
await key('q');
for (let i = 0; i < 50 && !ended(); i++) await nap(100);
await stop();
return { chromes: said, chrome, covered };
};
let asked = await asksChrome(), odd = 0;
// Chrome's page hears of the Tab that takes a suggestion behind the text of that or, in 3 of 26 runs of version 159, before it.
const isOdd = () => (asked.chromes.get(documents[0]) ?? []).some((of) => /^keydown,a,B,[^,]*,Tab,/.test(of));
while (page === 'suggestions' && isOdd() && odd < 5) { odd++; asked = await asksChrome(); }
if (page === 'suggestions') rows.push(['suggestions: Tab comes behind what it takes', !isOdd(), `Chrome had it the other way in ${odd} runs before`]);
const { chromes, chrome, covered } = asked;

said = new Map();
const dir = mkdtempSync(join(tmpdir(), 'pickers-')), script = join(dir, 'script'), file = (i) => join(dir, `${i}.ppm`);
const moved = (act) => {
  const [kind, a, b] = act.split(' ');
  if (kind === 'move') return `move ${a} ${Number(b) + TOP}`;
  if (kind === 'holds') return Array(Number(b)).fill(moved(`key ${a}`)).join('\n');
  if (kind !== 'key') return act;
  const text = { Enter: '\\r', Space: '\\s' }[a] ?? TEXTS[a] ?? '';
  return `key ${a === 'Space' ? '\\s' : a} ${codeOf(a)} ${KEYS[a]} ${text}`.trim();
};
const lines = steps.flatMap(([name, acts], i) => {
  const [x, y] = covered.get(name) ?? [];
  const own = acts.flatMap((act, i) => act === 'opens' ? ['changed'] : [...i === opener(acts) ? [`look ${x} ${y + TOP} 1 1`] : [], moved(act), 'wait 300']);
  return [...own.filter((act) => x !== undefined || !/^(look|changed)/.test(act)), 'wait 1000', `picture ${file(i)}`];
});
writeFileSync(script, ['wait 500', 'key F12 F12 123', 'wait 8000', ...lines, 'key q KeyQ 81 q', 'wait 60000'].join('\n') + '\n');
last = await hostSession(args, seed, { done: ended, ms: 150000, extra: ['--scripted-window', script, `--window-size=${SIZE[0]},${SIZE[1] + TOP}`] });

// How long the host's took behind the act that opened each.
const came = [...last.text.matchAll(/@CAME (\d+)/g)].map((of) => Number(of[1])), waited = new Map();
for (const [name, acts] of steps) if (covered.get(name)) waited.set(name, came.shift() - 300 * (acts.indexOf('opens') - 1 - opener(acts)));

const save = (i, ...both) => both.forEach((of, who) => writeFileSync(join(args.pictures, `${page}-${i}-${['chrome', 'host'][who]}.ppm`), Buffer.concat([Buffer.from(`P6\n${SIZE.join(' ')}\n255\n`), of])));
for (const [i, [name, acts]] of steps.entries()) {
  if (covered.get(name) === null) rows.push([`${page}: ${name}`, false, "Chrome's picker did not come"]);
  if (!existsSync(file(i))) { rows.push([`${page}: ${name}`, false, acts.includes('opens') ? "no picture: the host's picker did not come" : 'no picture']); continue; }
  const bytes = readFileSync(file(i)), head = /^P6\s(\d+)\s(\d+)\s255\s/.exec(bytes.subarray(0, 40).toString('latin1'));
  const own = bytes.subarray(head[0].length + SIZE[0] * TOP * 3);
  const [few, little] = FEW[page] ?? FEW.others;
  // Chrome's toolbar has a shadow over the first rows, and the corners of a picker's own window have another colour below them than the page.
  const beside = (want) => {
    let differs = 0, most = 0, first = null, last = null;
    for (let p = SIZE[0] * 8; p < SIZE[0] * SIZE[1]; p++) {
      const by = Math.max(...[0, 1, 2].map((k) => Math.abs(own[p * 3 + k] - want[p * 3 + k])));
      const at = [p % SIZE[0], Math.floor(p / SIZE[0])];
      if (by > 14) { differs++; first ??= at; last = at; }
      most = Math.max(most, by);
    }
    return { want, differs, most, first, last };
  };
  const { want, differs, most, first, last } = chrome.get(name).map(beside).sort((a, b) => a.differs - b.differs)[0];
  if (isApart) {
    // Whether a list is there, by a place below each field that only its list covers.
    const [theirs, ours] = [want, own].map((of) => [[160, 95], [330, 110], [470, 95], [160, 500]].map(([x, y]) => of.readUIntBE((y * SIZE[0] + x) * 3, 3) !== 0xeeeeff).join());
    rows.push([`${page}: ${name}`, theirs === ours, `lists: Chrome ${theirs}, host ${ours}`]);
    if (differs && args.pictures) save(i, want, own);
    continue;
  }
  rows.push([`${page}: ${name}`, differs === 0 || differs <= few && most <= little, `${differs} pixels differ, by at most ${most}${first ? `, from ${first} to ${last}` : ''}${covered.get(name) ? `; the host's picker came after ${waited.get(name)} ms, Chrome's within ${covered.get(name)[2]}` : ''}`]);
  if (differs && args.pictures) save(i, want, own);
}
rmSync(dir, { recursive: true, force: true });
// The move that a page hears as its list closes comes before or behind the key that goes up then, in either browser, and
// without a window manager Chrome's window gets the keys at some time around the first press.
const PARTS = [['the pointer', (of) => /^(pointer|mouse|click|wheel)/.test(of)], ['all else', (of) => !/^(mouse(move|out)|(focus|blur),,)/.test(of)]];
for (const name of documents) for (const [part, is] of PARTS) {
  const [want, got] = [chromes, said].map((of) => (of.get(name) ?? []).filter(is));
  const at = want.findIndex((of, i) => of !== got[i]), differs = at < 0 && want.length === got.length ? null : Math.max(at, 0);
  rows.push([`what ${name} heard of ${part}`, chromes.has(name) && differs === null, differs === null ? `${want.length} events` : `from ${differs}: Chrome ${want.slice(differs, differs + 6).join(' ')}; host ${got.slice(differs, differs + 6).join(' ')}`]);
}
}
server.close();
report(rows, last);
