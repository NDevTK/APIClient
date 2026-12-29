// The browser's own keys, against real Chrome's: what a loopback server is asked by each, what the page hears of it, and whether one that holds the
// key back keeps the browser from it. Chrome has its keys by X11 and apiclient-host by a window without a screen.
//
//   node testing/window_keys_native.mjs --chrome <binary> [--host <apiclient-host>] [--only <step,…>] [--log <file>]
"use strict";
import { spawn } from 'node:child_process';
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { chromeWindow } from './chrome_window.mjs';
import { hostArguments, killsLate, report } from './host_session.mjs';
import { TOP } from './window_places.mjs';

const args = hostArguments('window_keys_native.mjs', ['chrome'], ' [--host <apiclient-host>] [--only <step,…>] [--log <file>]');
const nap = (ms) => new Promise((r) => setTimeout(r, ms));

/* Each key that is pressed here: its `code`, X11's keycode, its `key` without and with Shift, and its `keyCode`. */
const KEYS = Object.fromEntries([
  ['ControlLeft', 37, 'Control', 'Control', 17], ['ShiftLeft', 50, 'Shift', 'Shift', 16], ['AltLeft', 64, 'Alt', 'Alt', 18], ['Escape', 9, 'Escape', 'Escape', 27], ['Tab', 23, 'Tab', 'Tab', 9],
  ['Enter', 36, 'Enter', 'Enter', 13], ['F5', 71, 'F5', 'F5', 116], ['ArrowLeft', 113, 'ArrowLeft', 'ArrowLeft', 37], ['ArrowRight', 114, 'ArrowRight', 'ArrowRight', 39],
  ['KeyR', 27, 'r', 'R', 82], ['KeyT', 28, 't', 'T', 84], ['KeyW', 25, 'w', 'W', 87], ['KeyL', 46, 'l', 'L', 76], ['KeyK', 45, 'k', 'K', 75], ['KeyD', 40, 'd', 'D', 68], ['KeyX', 53, 'x', 'X', 88],
  ['Digit1', 10, '1', '!', 49], ['Digit2', 11, '2', '@', 50], ['Digit9', 18, '9', '(', 57], ['PageDown', 117, 'PageDown', 'PageDown', 34], ['PageUp', 112, 'PageUp', 'PageUp', 33],
].map(([code, ...of]) => [code, of]));
const LINKS = ['a', 'b', 'held', 'slow'], HIGH = 60;
const on = (name) => ({ click: [60, LINKS.indexOf(name) * HIGH + 30] }), chord = (...codes) => ({ chord: codes });
const C = 'ControlLeft', S = 'ShiftLeft', A = 'AltLeft';

/* Each step begins where the one before it ended, with the page /a in the first tab and /b in the second. */
const STEPS = [
  ['another page', [on('b')]],
  ['back', [chord(A, 'ArrowLeft')]],
  ['forward', [chord(A, 'ArrowRight')]],
  ['F5', [chord('F5')]],
  ['Ctrl+R', [chord(C, 'KeyR')]],
  ['Ctrl+Shift+R', [chord(C, S, 'KeyR')]],
  ['Ctrl+F5', [chord(C, 'F5')]],
  ['Shift+F5', [chord(S, 'F5')]],
  ['the page that holds keys back', [on('held')]],
  ['F5 held', [chord('F5')]],
  ['Ctrl+R held', [chord(C, 'KeyR')]],
  ['back held', [chord(A, 'ArrowLeft')]],
  ['Ctrl+L held', [chord(C, 'KeyL'), chord('KeyX')]],
  ['Ctrl+T held', [chord(C, 'KeyT')]],
  ['Ctrl+W', [chord(C, 'KeyW')]],
  ['a tab behind', [{ click: on('b').click, held: C }]],
  ['Ctrl+2 held', [chord(C, 'Digit2')]],
  ['Ctrl+Tab held', [chord(C, 'Tab')]],
  ['Ctrl+1', [chord(C, 'Digit1')]],
  ['Ctrl+9 held', [chord(C, 'Digit9')]],
  ['Ctrl+PageDown held', [chord(C, 'PageDown')]],
  ['Ctrl+W there', [chord(C, 'KeyW')]],
  ['Ctrl+Shift+T held', [chord(C, S, 'KeyT')]],
  ['Ctrl+Shift+Tab', [chord(C, S, 'Tab')]],
  ['a click in it', [on('a')]],
  ['Ctrl+L', [chord(C, 'KeyL'), chord('KeyX')]],
  ['Escape there', [chord('Escape'), chord('Escape')]],
  ['and in the page', [{ click: [400, 400] }, chord('KeyX')]],
  ['Alt+D', [chord(A, 'KeyD'), chord('KeyX')]],
  ['a slow page', [{ click: [400, 400] }, on('slow')]],
  ['stopped', [chord('Escape')]],
  ['and once more', [chord('Escape')]],
];
const asked = args.only?.split(',');

let log = [];
const PAGE = (name) => `<!doctype html><title>${name}</title><body style="margin:0">${LINKS.map((of) => `<a href="/${of}" style="display:block;width:120px;height:${HIGH}px">${of}</a>`).join('')}<script src="/part"></script><script>
let count = 0; const notes = (...of) => fetch("/note?" + encodeURIComponent(JSON.stringify(["${name}", performance.timeOrigin + performance.now() + count++ / 1e4, of.join(" ")])), { keepalive: true });
for (const kind of ["keydown", "keyup", "keypress"]) addEventListener(kind, (e) => { ${name === 'held' ? 'if (kind === "keydown") e.preventDefault();' : ''} if (!["Control", "Shift", "Alt"].includes(e.key)) notes(kind, e.key, ...["ctrlKey", "shiftKey", "altKey", "repeat"].filter((of) => e[of])); });
let isLeft = false; addEventListener("pagehide", () => { isLeft = true; }); addEventListener("visibilitychange", () => isLeft || notes(document.visibilityState));
addEventListener("load", () => notes("loads", history.length));
</script>`;
const server = createServer((req, res) => {
  const [path, query] = req.url.split('?');
  if (path === '/note') { log.push(['note', ...JSON.parse(decodeURIComponent(query))]); return res.end(); }
  const name = path.slice(1);
  if (!LINKS.includes(name) && name !== 'part') { res.writeHead(404); return res.end(); }
  log.push(['asked', name, ['cache-control', 'pragma'].map((of) => req.headers[of] ?? '-').join()]);
  res.writeHead(200, { 'content-type': name === 'part' ? 'text/javascript' : 'text/html', 'cache-control': 'max-age=1000' });
  if (name === 'part') return res.end('0;');
  if (name !== 'slow') return res.end(PAGE(name));
  res.write(PAGE(name));
  res.on('close', () => log.push(['asked', 'slow', 'given up']));
});
await new Promise((r) => server.listen(0, '127.0.0.1', r));
const seed = `http://a.test:${server.address().port}/a`;

/* What came of the step, in an order that does not go by which connection was quicker. */
function came() {
  // The two pages of a step are in two processes, and which
  // document has the key as it goes up behind one that led to another goes by how quick each was.
  const notes = log.filter(([kind]) => kind === 'note').sort((a, b) => a[1].localeCompare(b[1]) || a[2] - b[2]).map(([, of, , text]) => `${of}: ${text}`)
    .filter((of, i, all) => !of.includes('keyup') || all.slice(0, i).includes(of.replace('keyup', 'keydown')) && !all.some((one) => one.endsWith('hidden') || one.includes(': loads')));
  return [...log.filter(([kind]) => kind === 'asked').map(([, ...of]) => of.join(' ')), ...notes];
}

/* The most that a step waits for what is to come of it: a machine with much to do has Chrome say it late, and then it would stand in the next step. */
const LATE = 10000;
/* What came of each step. Where the other browser's are known, each has until LATE to say the same: what it says else, or not, is the difference. */
async function goes(does, others = null) {
  const all = new Map();
  await nap(1500);
  for (const [name, acts] of STEPS) {
    if (asked && !asked.includes(name)) continue;
    log = [];
    for (const act of acts) { await does(act); await nap(250); }
    await nap(700);
    const wanted = JSON.stringify(others?.get(name));
    for (const end = Date.now() + LATE; wanted && JSON.stringify(came()) !== wanted && Date.now() < end;) await nap(50);
    all.set(name, came());
  }
  return all;
}

async function chromes(others) {
  const c = await chromeWindow(args.chrome, [800, 520], ['--disable-features=HttpsUpgrades,BackForwardCache']);
  await c.send('Page.navigate', { url: seed });
  await nap(1000);
  // Its window began with a page of its own.
  await c.send('Page.resetNavigationHistory');
  const press = async (codes, inside = async () => {}) => {
    for (const code of codes) { await c.pointer.key(KEYS[code][0], true); await nap(20); }
    await inside();
    for (const code of codes.toReversed()) { await c.pointer.key(KEYS[code][0], false); await nap(20); }
  };
  const click = async ([x, y]) => { await c.pointer.move(c.corner[0] + x, c.corner[1] + y); await c.pointer.button(1, true); await c.pointer.button(1, false); await nap(50); };
  return goes((act) => (act.chord ? press(act.chord) : act.held ? press([act.held], () => click(act.click)) : click(act.click)), others).finally(() => c.stop());
}
if (!args.host) { for (const [name, of] of await chromes()) console.log(name, '\n   ', of.join('\n    ')); process.exit(); }

const profile = mkdtempSync(join(tmpdir(), 'window-keys-'));
log = [];
const env = Object.fromEntries(Object.entries(process.env).filter(([k]) => !/^https?_proxy$/i.test(k)));
const host = spawn(args.host, ['--user-data-dir', profile, '--host-resolver-rules', 'MAP * 127.0.0.1', '--disable-solver', '--scripted-window', '-', '--window-size=1440,900', '--seed', seed], { stdio: ['pipe', 'ignore', 'pipe'], env });
let text = '';
host.stderr.on('data', (d) => { text += d; });
host.stdin.on('error', () => { /* it ended, which `close` reads */ });
const ended = new Promise((r) => host.on('close', (code, signal) => r(signal ?? String(code))));
const does = (...lines) => host.stdin.write(`${lines.join('\n')}\n`);
/* A press before the first picture of a page is no press on it. */
for (const end = Date.now() + 30000; !log.some(([kind, , , said]) => kind === 'note' && said.startsWith('loads')) && Date.now() < end;) await nap(100);
does('drawn');
/* The lines of a key's half, with the text that it enters. */
const half = (codes) => (kind) => (code) => {
  const [, plain, shifted, number] = KEYS[code], shift = codes.includes(S), key = shift ? shifted : plain;
  const enters = key.length === 1 && !codes.includes(C) && !codes.includes(A);
  return `${kind} ${key} ${code} ${number}${enters && kind === 'down' ? ` ${key}` : ''}`;
};
const at = ([x, y]) => [`move ${x} ${TOP + y}`, 'press', 'release'];
const found = await goes((act) => {
  const codes = act.chord ?? (act.held ? [act.held] : []), of = half(codes);
  does(...codes.map(of('down')), ...(act.click ? at(act.click) : []), 'wait 60', ...codes.toReversed().map(of('up')));
});
host.stdin.end();
const kill = killsLate(host, 20000);
const code = await ended;
clearTimeout(kill);
rmSync(profile, { recursive: true, force: true });
if (args.log) writeFileSync(args.log, text);
const chrome = await chromes(found);
server.closeAllConnections();
server.close();
const rows = [...chrome].map(([name, of]) => [name, JSON.stringify(of) === JSON.stringify(found.get(name)), JSON.stringify(of) === JSON.stringify(found.get(name)) ? of.length : `Chrome ${JSON.stringify(of)}, host ${JSON.stringify(found.get(name))}`]);
report(rows, { code, text });
