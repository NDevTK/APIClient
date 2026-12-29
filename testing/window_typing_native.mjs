// What a person types and pastes into fields and what is edited, in the window, against real Chrome's: the pages `typed-numbers` and `text-input` of
// renderer/page/tests/cases, with the acts that each names at its head. Chrome has its keys by X11 and apiclient-host by a window without a
// screen, so each key is one of the person's from the system on, and what they paste went through the system's clipboard.
//
//   node testing/window_typing_native.mjs --chrome <binary> --host <apiclient-host> [--of <page>]
"use strict";
import { spawn } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { chromeWindow } from './chrome_window.mjs';
import { hostArguments, killsLate, report } from './host_session.mjs';

const args = hostArguments('window_typing_native.mjs', ['chrome', 'host'], ' [--of <page>]');
const nap = (ms) => new Promise((r) => setTimeout(r, ms));

/* Of each key: X11's keycode on a US keyboard, its `code`, its `keyCode`, and whether Shift is held for it. */
const KEYS = {
  Tab: [23, 'Tab', 9], Enter: [36, 'Enter', 13], Backspace: [22, 'Backspace', 8], Space: [65, 'Space', 32], F2: [68, 'F2', 113], F4: [70, 'F4', 115], F8: [74, 'F8', 119], F9: [75, 'F9', 120],
  Shift: [50, 'ShiftLeft', 16], Control: [37, 'ControlLeft', 17], '-': [20, 'Minus', 189], '.': [60, 'Period', 190], ',': [59, 'Comma', 188], '+': [21, 'Equal', 187, true], '@': [11, 'Digit2', 50, true],
};
for (const [i, c] of [...'1234567890'].entries()) KEYS[c] = [10 + i, `Digit${c}`, c.charCodeAt(0)];
for (const [first, row] of [[24, 'qwertyuiop'], [38, 'asdfghjkl'], [52, 'zxcvbnm']]) for (const [i, c] of [...row].entries()) KEYS[c] = [first + i, `Key${c.toUpperCase()}`, c.toUpperCase().charCodeAt(0)];

const NAMES = args.of ? [args.of] : ['typed-numbers', 'text-input'];
const cases = Object.fromEntries(NAMES.map((name) => {
  const page = readFileSync(new URL(`../renderer/page/tests/cases/${name}.html`, import.meta.url), 'utf8');
  const acts = /<!-- person ([^>]*) -->/.exec(page)[1].split(/;\s*/).map((act) => act.trim().split(/\s+/)).filter(([act]) => act === 'down' || act === 'up');
  return [name, { page, acts }];
}));

let lines = [];
const PRINT = '{ window.print = (...of) => { said.push(of.map(String).join(" ")); }; const said = []; setInterval(() => { if (said.length) fetch("/says", { method: "POST", body: JSON.stringify(said.splice(0)) }); }, 50); }';
const server = createServer((request, response) => {
  const name = request.url.slice(1);
  if (request.method === 'POST') {
    const parts = [];
    return void request.on('data', (part) => parts.push(part)).on('end', () => { lines.push(...JSON.parse(Buffer.concat(parts))); response.end(); });
  }
  if (!cases[name]) { response.writeHead(404); return void response.end(); }
  response.writeHead(200, { 'content-type': 'text/html; charset=utf-8', 'cache-control': 'no-store' });
  response.end(cases[name].page.replace('/*print*/', () => PRINT));
});
await new Promise((r) => server.listen(0, '127.0.0.1', r));
const address = (name) => `http://localhost:${server.address().port}/${name}`;
const says = async () => { for (let was = -1; was !== lines.length;) { was = lines.length; await nap(1000); } return lines.splice(0); };

const c = await chromeWindow(args.chrome, [800, 520]);
const chrome = new Map();
for (const [name, { acts }] of Object.entries(cases)) {
  await c.send('Page.navigate', { url: address(name) });
  await nap(1500);
  for (const [act, key] of acts) {
    const [code, , , shifts] = KEYS[key];
    if (shifts && act === 'down') await c.pointer.key(KEYS.Shift[0], true);
    await c.pointer.key(code, act === 'down');
    if (shifts && act === 'up') await c.pointer.key(KEYS.Shift[0], false);
    await nap(30);
  }
  chrome.set(name, await says());
}
await c.stop();

const found = new Map(), codes = [];
let text = '';
for (const [name, { acts }] of Object.entries(cases)) {
  const profile = mkdtempSync(join(tmpdir(), 'window-typing-'));
  const env = Object.fromEntries(Object.entries(process.env).filter(([k]) => !/^https?_proxy$/i.test(k)));
  const host = spawn(args.host, ['--user-data-dir', profile, '--host-resolver-rules', 'MAP * 127.0.0.1', '--disable-solver', '--scripted-window', '-', '--window-size=1440,900', '--seed', address(name)], { stdio: ['pipe', 'ignore', 'pipe'], env });
  host.stderr.on('data', (d) => { text += d; });
  host.stdin.on('error', () => { /* it ended, which `close` reads */ });
  const ended = new Promise((r) => host.on('close', (code, signal) => r(signal ?? String(code))));
  for (let i = 0; !lines.length && i < 300; i++) await nap(100);
  await nap(500);
  let holds = false;
  for (const [act, key] of acts) {
    const [, code, number] = KEYS[key];
    if (key === 'Control') holds = act === 'down';
    // As a line of the script has them, whose words are apart by spaces.
    const own = key === 'Space' ? '\\s' : key, typed = key === 'Enter' ? '\\r' : own;
    const enters = act === 'down' && !holds && (typed.length === 1 || typed.startsWith('\\')) ? ` ${typed}` : '';
    host.stdin.write(`${act} ${own} ${code} ${number}${enters}\nwait 30\n`);
  }
  found.set(name, await says());
  host.kill('SIGTERM');
  const kill = killsLate(host, 20000);
  codes.push(await ended);
  clearTimeout(kill);
  rmSync(profile, { recursive: true, force: true });
}
server.closeAllConnections();
server.close();
const rows = [];
for (const [name, of] of chrome) {
  const own = found.get(name);
  rows.push([`${name}: Chrome's page came to its end`, of.length > 20, `${of.length} lines`]);
  const wrong = of.map((line, i) => [line, own[i]]).filter(([a, b]) => a !== b);
  rows.push([`${name}: each line as Chrome's`, !wrong.length && own.length === of.length, wrong.length ? wrong.slice(0, 4).map(([a, b]) => `Chrome ${a}, host ${b}`).join('; ') : `${own.length} lines`]);
}
report(rows, { code: codes.find((code) => code !== '0') ?? '0', text });
