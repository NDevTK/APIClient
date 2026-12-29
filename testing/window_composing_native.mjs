// A letter that a dead key and the one behind it make together, by X11 or by Windows in both windows, and there one of AltGr: what a page hears of it, against real Chrome's. And what an input
// method has under way and writes in the browser's own lines, by a window without a screen: the address, the words to find and the answer of a prompt.
//
//   node testing/window_composing_native.mjs --chrome <binary> --host <apiclient-host>
"use strict";
import { spawn, spawnSync } from 'node:child_process';
import { mkdtempSync, rmSync } from 'node:fs';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { chromeWindow } from './chrome_window.mjs';
import { hostArguments, killsLate, report } from './host_session.mjs';
import { ADDRESS, TOP, click, command } from './window_places.mjs';

const args = hostArguments('window_composing_native.mjs', ['chrome', 'host']);
const nap = (ms) => new Promise((r) => setTimeout(r, ms));

/* X11's keycodes. Q is the dead key: a circumflex, and an acute with Shift. On Windows it is the quote of the layout US International: an acute, and a
 * diaeresis with Shift. */
const IS_WINDOWS = process.platform === 'win32', INTERNATIONAL = '00020409';
const KEY = { q: IS_WINDOWS ? 48 : 24, AltGr: 108, r: 27, e: 26, x: 53, z: 52, Shift: 50, Escape: 9, Space: 65, Enter: 36, Left: 113, Tab: 23 };
const DEAD = [0xfe52, 0xfe51], WAS = [0x71, 0x51];
const FIELD = [150, 60], ELEMENT = [150, 180], SECRET = [150, 290];
/* Each step's keys one after another, or the press of a place. */
const STEPS = [
  ['a letter', 'q', 'e'], ['with Shift', 'Shift+q', 'e'], ['two of them', 'q', 'q'], ['no letter', 'q', 'x'], ['Escape', 'q', 'Escape'], ['a space', 'q', 'Space'], ['Enter', 'q', 'Enter'],
  ['an arrow', 'q', 'Left'], ['a press elsewhere', 'q', ELEMENT], ['in an element', 'q', 'e', 'z'], ['Tab', 'q', 'Tab'], ['a secret', SECRET, 'q', 'e'],
  ...IS_WINDOWS ? [['AltGr', FIELD, 'AltGr+e'], ['AltGr without a letter', 'AltGr+r'], ['AltGr and Shift', 'Shift+AltGr+e'],
    // Each side of the wheel, which X11 has as buttons.
    ...[5, 4, 7, 6].map((turn) => [`the wheel ${turn}`, ELEMENT, turn])] : [],
];

/* Releases that one of both alone tells of, and which: InputMethodAuraLinux::DispatchKeyEvent of Chrome drops one that GTK takes for a letter under way, and
 * keeps that of a dead key until the next key. */
const APART = IS_WINDOWS ? {} : { 'with Shift': ['host', 'Shift'], 'Enter': ['host', 'Enter'], 'a press elsewhere': ['host', 'Dead'], 'in an element': ['Chrome', 'Dead'] };

const PAGE = `<!doctype html><meta charset="utf-8"><title>composing</title><body style="margin:0"><style>body > * { position: absolute; left: 50px; width: 300px; height: 80px; box-sizing: border-box; }</style>
<textarea id="field" style="top:20px">x</textarea><div id="element" contenteditable style="top:140px">x</div><input id="secret" type="password" style="top:270px;height:40px"><p style="top:330px">été 漢字</p><script>
const said = []; setInterval(() => { if (said.length) fetch('/says', { method: 'POST', body: JSON.stringify(said.splice(0)) }); }, 40);
const at = () => { const on = document.activeElement, own = getSelection(); return 'value' in on ? [on.value, on.selectionStart, on.selectionEnd] : on === element ? [on.innerHTML, own.anchorOffset, own.focusOffset] : [on.localName]; };
for (const kind of ['keydown', 'keypress', 'keyup', 'compositionstart', 'compositionupdate', 'compositionend', 'beforeinput', 'textInput', 'input', 'change', 'blur', 'wheel']) addEventListener(kind, (e) => {
  said.push(JSON.stringify([kind, e.key, e.code, e.keyCode, e.isComposing, e.inputType, e.data, ...at()]));
  if (kind === 'wheel') said.push([e.deltaX, e.deltaY, e.deltaMode].join(' '));
  if (e.key === 'F2' && kind === 'keydown') setTimeout(() => said.push('answered ' + prompt('words')));
  if (e.key === 'F4' && kind === 'keydown') said.push('found ' + getSelection());
}, true);
field.focus(); field.setSelectionRange(1, 1); said.push('ready');
</script>`;
let lines = [], asked = [];
const server = createServer((request, response) => {
  if (request.method === 'POST') {
    const parts = [];
    return void request.on('data', (part) => parts.push(part)).on('end', () => { lines.push(...JSON.parse(Buffer.concat(parts))); response.end(); });
  }
  asked.push(decodeURIComponent(request.url));
  response.writeHead(200, { 'content-type': 'text/html; charset=utf-8', 'cache-control': 'no-store' });
  response.end(PAGE);
});
await new Promise((r) => server.listen(0, '127.0.0.1', r));
const origin = `localhost:${server.address().port}`;
const says = async () => { for (let was = -1; was !== lines.length;) { was = lines.length; await nap(400); } return lines.splice(0); };
const isReady = async () => { for (let i = 0; !lines.includes('ready') && i < 300; i++) await nap(100); await nap(800); lines.splice(0); };

/* The steps in the window whose page begins at a corner of the screen. */
async function takes(pointer, [left, top]) {
  const said = new Map();
  for (const [name, ...acts] of STEPS) {
    for (const act of acts) {
      if (Number.isInteger(act)) for (const isDown of [true, false]) await pointer.button(act, isDown);
      else if (Array.isArray(act)) {
        await pointer.move(left + act[0], top + act[1]);
        for (const isDown of [true, false]) { await nap(60); await pointer.button(1, isDown); }
      } else {
        const keys = act.split('+').map((key) => KEY[key]);
        for (const key of keys) { await pointer.key(key, true); await nap(60); }
        for (const key of keys.reverse()) { await pointer.key(key, false); await nap(60); }
      }
      await nap(100);
    }
    said.set(name, await says());
  }
  return said;
}

/* Has the window in front take the layout with the dead keys. Chrome reads a layout at the first key that comes by it, and a dead key would be forgotten by that. */
async function international(pointer) {
  await pointer.layout(INTERNATIONAL);
  for (const isDown of [true, false]) await pointer.key(KEY.Shift, isDown);
  await says();
}

let text = '';
const env = Object.fromEntries(Object.entries(process.env).filter(([k]) => !/^https?_proxy$/i.test(k)));
const codes = [];
/* A host with these arguments while `does` is at work with it. */
async function withHost(more, given, does) {
  const profile = mkdtempSync(join(tmpdir(), 'window-composing-'));
  const host = spawn(args.host, ['--user-data-dir', profile, '--host-resolver-rules', 'MAP * 127.0.0.1', '--disable-solver', ...more, '--seed', `http://${origin}/`], { stdio: ['pipe', 'ignore', 'pipe'], env: given });
  host.stderr.on('data', (d) => { text += d; });
  host.stdin.on('error', () => { /* it ended, which `close` reads */ });
  const ended = new Promise((r) => host.on('close', (code, signal) => r(signal ?? String(code))));
  await isReady();
  const out = await does(host);
  // A window of Windows is asked to close, which no signal does there.
  if (process.platform === 'win32' && more.includes('--window')) spawnSync('taskkill', ['/pid', String(host.pid)]);
  else if (more.includes('--window')) host.kill('SIGTERM');
  else host.stdin.end();
  const kill = killsLate(host, 20000);
  codes.push(await ended);
  clearTimeout(kill);
  rmSync(profile, { recursive: true, force: true });
  return out;
}

const c = await chromeWindow(args.chrome, [800, 420]);
if (!IS_WINDOWS) await c.pointer.enters(KEY.q, DEAD);
await c.send('Page.navigate', { url: `http://${origin}/` });
await isReady();
if (IS_WINDOWS) await international(c.pointer);
const chrome = await takes(c.pointer, c.corner);
await c.send('Page.navigate', { url: 'about:blank' });
await says();
const SIZE = [820, 560], { XMODIFIERS, ...bare } = env;
const own = await withHost(['--window', `--window-size=${SIZE}`], { ...bare, ...c.pointer.env }, async () => {
  if (!await c.pointer.focus(...SIZE)) throw new Error(`the host has no window there: ${text.trim().split('\n').slice(-5).join('\n')}`);
  if (IS_WINDOWS) await international(c.pointer);
  await nap(500);
  // The side of a window of Windows is before its inner area.
  return takes(c.pointer, [IS_WINDOWS ? c.corner[0] : 0, TOP]);
});
if (!IS_WINDOWS) await c.pointer.enters(KEY.q, WAS);
await c.stop();

const rows = [];
for (const [name, of] of chrome) {
  const said = own.get(name), [who, key] = APART[name] ?? [];
  if (who) {
    const [has, other] = who === 'host' ? [said, of] : [of, said], is = (line) => line.startsWith(`["keyup","${key}"`), count = (all) => all.filter(is).length;
    rows.push([`${name}: ${who} alone tells of the release of ${key}`, count(has) === count(other) + 1, `${count(has)} and ${count(other)}`]);
    if (has.some(is)) has.splice(has.findIndex(is), 1);
  }
  const at = of.findIndex((line, i) => line !== said[i]);
  rows.push([`${name}: as Chrome's page hears it`, of.length > 0 && at < 0 && said.length === of.length, at < 0 ? `${said.length} lines of ${of.length}` : `from line ${at} on\n    Chrome ${of.slice(at).join(' ')}\n    host ${said.slice(at).join(' ')}`]);
}
const hears = (what, is, had) => rows.push([what, is, JSON.stringify(had)?.slice(0, 300)]);
await withHost(['--scripted-window', '-', `--window-size=${SIZE}`], env, async (host) => {
  const acts = async (...all) => { for (const act of all) host.stdin.write(`${act}\nwait 30\n`); await nap(all.length * 40 + 1000); return says(); };
  const taken = ['down Process KeyN 229', 'up n KeyN 78'], enter = 'key Enter Enter 13 \\r';
  await acts(...click(FIELD[0], TOP + FIELD[1]), ...taken, 'composes にほ', ...taken, 'composes 日本', 'writes 日本');
  const heard = await acts('key F4 F4 115');
  hears('a page has the text that is written once', heard.some((line) => line.includes('"x日本"')), heard);
  // What Windows has of a dead key that makes no letter with the one behind it, on every system.
  const typed = (await acts('key Enter Enter 13 \'\\r', 'key x KeyX 88 \'x')).filter((line) => /^\["keypress/.test(line)).map((line) => { const [, key, code, number, , , , value] = JSON.parse(line); return [key, code, number, value].join(); });
  hears('each character of a key is typed by itself', typed.join(' ') === "',Enter,39,x日本 Enter,Enter,13,x日本' ',KeyX,39,x日本'\n x,KeyX,120,x日本'\n'", typed);
  asked = [];
  await acts(...ADDRESS, `composes ${origin}/zu`, ...taken, `composes ${origin}/日`, ...taken, `writes ${origin}/日本`, enter);
  await nap(1500);
  hears('the address that was composed is asked for', asked[0] === '/日本', asked);
  await says();
  await acts(...command('key f KeyF 70'), ...taken, 'composes か', ...taken, 'composes 漢', ...taken, 'writes 漢字');
  const found = await acts('key Escape Escape 27', 'key F4 F4 115');
  hears('the words that were composed are found', found.includes('found 漢字'), found);
  const answered = await acts(...click(FIELD[0], TOP + FIELD[1]), 'key F2 F2 113', 'wait 600', ...taken, 'composes え', ...taken, 'composes 絵', 'writes 絵', 'composes も', enter);
  hears('a prompt answers what was written and what was under way', answered.includes('answered 絵も'), answered);
});
server.closeAllConnections();
server.close();
report(rows, { code: codes.find((code) => code !== '0') ?? '0', text });
