// The lists that selects drop down, against real Chrome's. One loopback server serves a page by the name a.test with selects of several styles and
// one in a frame of b.test. The pointer opens them, goes over them, chooses in them, leaves them and presses beside them, and keys do, and
// the pixels of the screen behind each act are compared with those of Chrome's window with its list over it, and the events that each document
// heard. No list here reaches beyond the window, where Chrome's may go and the host's does not. `--pictures <dir>` keeps the two pictures of
// each step that differs, as PPM files.
//
//   node testing/pickers_native.mjs --chrome <binary> --host <apiclient-host> [--pictures <dir>]
"use strict";
import { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { chromeWindow } from './chrome_window.mjs';
import { hostArguments, hostSession, report } from './host_session.mjs';
import { TOP } from './window_places.mjs';

const args = hostArguments('pickers_native.mjs', ['chrome', 'host'], ' [--pictures <dir>]');
const SIZE = [800, 620];
const KEYS = { ArrowDown: 40, ArrowUp: 38, Enter: 13, Escape: 27, Tab: 9, End: 35, Space: 32, F4: 115, t: 84 };
const TEXTS = { Enter: '\r', Space: ' ', t: 't', q: 'q' };

const NOTES = `<script>const noted = [];
for (const kind of ["pointerdown", "pointerup", "mousedown", "mouseup", "mousemove", "mouseout", "click", "wheel", "keydown", "keypress", "keyup", "input", "change", "focus", "blur"])
  addEventListener(kind, (e) => { const s = e.target.closest?.("select"); noted.push([kind, e.target === document ? "document" : e.target.id || e.target.localName, s?.value, s?.matches(":open"), e.key, e.clientX, e.clientY, e.detail, e.button, e.buttons, e.pointerType].join()); }, { capture: true, passive: false });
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
  inner: `<!doctype html><body style="margin:0;background:#fed">${NOTES}<select id=g style="left:20px;top:20px;position:absolute"><option>in a frame<option>over what is around it<option>and more</select>`,
};
/* What the person does before each picture. */
const STEPS = [
  ['as it is', []],
  ['a list', ['move 60 50', 'press', 'release']],
  ['over an option', ['move 80 120']],
  ['over one that is disabled', ['move 80 150']],
  ['chosen', ['move 80 210', 'press', 'release']],
  ['the same again', ['move 60 50', 'press', 'release']],
  ['by the keys', ['key ArrowUp', 'key ArrowUp']],
  ['taken', ['key Enter']],
  ['opened by a key', ['key Space']],
  ['left', ['key Escape']],
  ['dragged into', ['press', 'move 80 90', 'move 80 100']],
  ['and let go', ['release']],
  ['colours', ['move 400 55', 'press', 'release', 'move 400 90']],
  ['a press on the button', ['move 80 480', 'press', 'release']],
  ['the button held', ['press']],
  ['a long one', ['release', 'move 700 55', 'press', 'release', 'key End']],
  ['turned', ['move 700 150', 'wheel 0 -120']],
  ['a turn elsewhere', ['move 200 300', 'wheel 0 120']],
  ['a dark one', ['move 590 110', 'press', 'release']],
  ['from right to left', ['key Escape', 'move 730 110', 'press', 'release']],
  ['a letter', ['key t']],
  ['one in a frame', ['key Tab', 'move 340 230', 'press', 'release']],
  ['chosen in it', ['move 340 290', 'press', 'release']],
  ['a last press', ['move 200 300', 'press', 'release']],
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
const DOCUMENTS = ['/', '/inner'];
const ended = () => said.size === DOCUMENTS.length;

const { send, pointer, corner, stop } = await chromeWindow(args.chrome, SIZE);
const key = async (name) => {
  const typed = { key: name === 'Space' ? ' ' : name, code: name.length === 1 ? `Key${name.toUpperCase()}` : name, windowsVirtualKeyCode: KEYS[name] ?? 81 };
  await send('Input.dispatchKeyEvent', { type: TEXTS[name] ? 'keyDown' : 'rawKeyDown', ...typed, text: TEXTS[name] });
  await send('Input.dispatchKeyEvent', { type: 'keyUp', ...typed });
};
await pointer.move(0, 0);
await send('Page.navigate', { url: seed });
await nap(3000);
const chrome = new Map();
for (const [name, acts] of STEPS) {
  for (const act of acts) {
    const [kind, a, b] = act.split(' ');
    if (kind === 'move') await pointer.move(Number(a) + corner[0], Number(b) + corner[1]);
    if (kind === 'press' || kind === 'release') await pointer.button(1, kind === 'press');
    if (kind === 'wheel') { const of = Number(b) < 0 ? 4 : 5; await pointer.button(of, true); await pointer.button(of, false); }
    if (kind === 'key') await key(a);
    await nap(300);
  }
  await nap(700);
  chrome.set(name, await pointer.picture(...corner, ...SIZE));
}
await key('q');
for (let i = 0; i < 50 && !ended(); i++) await nap(100);
const chromes = said;
await stop();

said = new Map();
const dir = mkdtempSync(join(tmpdir(), 'pickers-')), script = join(dir, 'script'), file = (i) => join(dir, `${i}.ppm`);
const moved = (act) => {
  const [kind, a, b] = act.split(' ');
  if (kind === 'move') return `move ${a} ${Number(b) + TOP}`;
  if (kind !== 'key') return act;
  const text = { Enter: '\\r', Space: '\\s', t: 't' }[a] ?? '';
  return `key ${a === 'Space' ? '\\s' : a} ${a.length === 1 ? `Key${a.toUpperCase()}` : a} ${KEYS[a]} ${text}`.trim();
};
const lines = STEPS.flatMap(([, acts], i) => [...acts.flatMap((act) => [moved(act), 'wait 300']), 'wait 1000', `picture ${file(i)}`]);
writeFileSync(script, ['wait 500', 'key F12 F12 123', `resize ${SIZE[0]} ${SIZE[1] + TOP}`, 'wait 8000', ...lines, 'key q KeyQ 81 q', 'wait 60000'].join('\n') + '\n');
const last = await hostSession(args, seed, { done: ended, ms: 90000, extra: ['--scripted-window', script] });
server.close();

const rows = [];
for (const [i, [name]] of STEPS.entries()) {
  if (!existsSync(file(i))) { rows.push([name, false, 'no picture']); continue; }
  const bytes = readFileSync(file(i)), head = /^P6\s(\d+)\s(\d+)\s255\s/.exec(bytes.subarray(0, 40).toString('latin1'));
  const own = bytes.subarray(head[0].length + SIZE[0] * TOP * 3), want = chrome.get(name);
  let differs = 0, most = 0, first = null;
  // Chrome's toolbar has a shadow over the first rows, and the corners of its list's own window are darker by 14.
  for (let p = SIZE[0] * 8; p < SIZE[0] * SIZE[1]; p++) {
    const by = Math.max(...[0, 1, 2].map((k) => Math.abs(own[p * 3 + k] - want[p * 3 + k])));
    if (by > 14) { differs++; first ??= [p % SIZE[0], Math.floor(p / SIZE[0])]; }
    most = Math.max(most, by);
  }
  rows.push([name, differs === 0, `${differs} pixels differ, by at most ${most}${first ? `, first at ${first}` : ''}`]);
  if (differs && args.pictures) for (const [who, of] of [['chrome', want], ['host', own]]) writeFileSync(join(args.pictures, `${i}-${who}.ppm`), Buffer.concat([Buffer.from(`P6\n${SIZE.join(' ')}\n255\n`), of]));
}
rmSync(dir, { recursive: true, force: true });
// The move that a page hears as its list closes comes before or behind the key that goes up then, in either browser, and
// without a window manager Chrome's window gets the keys at some time around the first press.
const PARTS = [['the pointer', (of) => /^(pointer|mouse|click|wheel)/.test(of)], ['all else', (of) => !/^(mouse(move|out)|(focus|blur),,)/.test(of)]];
for (const name of DOCUMENTS) for (const [part, is] of PARTS) {
  const [want, got] = [chromes, said].map((of) => (of.get(name) ?? []).filter(is));
  const at = want.findIndex((of, i) => of !== got[i]), differs = at < 0 && want.length === got.length ? null : Math.max(at, 0);
  rows.push([`what ${name} heard of ${part}`, chromes.has(name) && differs === null, differs === null ? `${want.length} events` : `from ${differs}: Chrome ${want.slice(differs, differs + 6).join(' ')}; host ${got.slice(differs, differs + 6).join(' ')}`]);
}
if (args.pictures) writeFileSync(join(args.pictures, 'heard.json'), JSON.stringify([[...chromes], [...said]]));
report(rows, last);
