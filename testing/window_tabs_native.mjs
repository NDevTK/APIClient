// Several pages in one window, with no screen: apiclient-host --scripted-window follows links with Ctrl, with the button in the middle and
// into a new window, goes from tab to tab, takes one to another place, and closes them by its cross, by a key and by the middle button. The
// colour of the page that stands before the person and what the server was asked say where each act led; host/src/tab_strip_model.rs has
// Chromium's rules for that.
// `--pictures <dir>` keeps what the window showed, as PPM files.
//
//   node testing/window_tabs_native.mjs --host <apiclient-host> [--pictures <dir>] [--log <file>]
"use strict";
import { copyFileSync, existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { hostArguments, hostSession, report } from './host_session.mjs';
import { TOP, command, go } from './window_places.mjs';

const args = hostArguments('window_tabs_native.mjs', ['host'], ' [--pictures <dir>] [--log <file>]');
// Links of 100 pixels each, one below the other, on a page of its own colour, whose title is its name.
const COLORS = { a: 'c80000', b: '00c800', c: '0000c8', d: 'c8c800', e: 'c800c8', '\u{4e2d}': '00c8c8' };
const link = (to, more = '') => `<a href="/${encodeURIComponent(to)}" ${more} style="display:block;height:100px;width:200px"></a>`;
const LINKS = { a: link('b') + link('c') + link('d', 'target=_blank') + '<div id=opens style="height:100px" onclick="window.open(\'/e\'); window.open(\'/none\')"></div>' + link('\u{4e2d}', 'target=_blank') };
const asked = [], seen_as = [];
const server = createServer((req, res) => {
  const name = decodeURIComponent(req.url.slice(1));
  if (name === 'favicon.ico') { res.writeHead(404); return res.end(); }
  if (name.startsWith('is ')) { seen_as.push(name.slice(3)); return res.end(); }
  asked.push(name);
  res.writeHead(200, { 'Content-Type': 'text/html; charset=utf-8' });
  // The first page opens one by itself, which it may not.
  return res.end(`<!doctype html><title>${name}</title><body style="margin:0;background:#${COLORS[name]}">${LINKS[name] ?? ''}<script>${name === 'a' ? 'open("/unasked")' : ''}
const says = () => fetch('/is ' + document.title + ' ' + document.visibilityState); says(); document.addEventListener('visibilitychange', says);</script>`);
});
await new Promise((r) => server.listen(0, '127.0.0.1', r));
const port = server.address().port;

const dir = mkdtempSync(join(tmpdir(), 'tabs-')), rows = [], lines = [];
let count = 0;
/* What the person does, and which page stands before them then, with what the strip has: the colour in the middle of each tab. */
const step = (what, acts, page) => {
  const file = join(dir, `${count++}.ppm`);
  lines.push(...acts, 'wait 1500', `picture ${file}`);
  rows.push([what, file, page]);
};
const at = (row) => `move 50 ${TOP + 100 * row + 50}`, click = (button = '') => [`press${button}`, `release${button}`];
const key = (code, number) => `key ${code.at(-1).toLowerCase()} ${code} ${number}`;
const control = (...acts) => ['down Control ControlLeft 17', ...acts, 'up Control ControlLeft 17'];
const tab = (place, tabs) => `move ${8 + (place + 0.4) * Math.min(260, (1400 - 16 - 34) / tabs)} 20`;
lines.push('wait 500', 'key F12 F12 123', 'wait 2500');
step('the first page', [], 'a');
step('a link with Ctrl opens behind it', [at(0), ...command(...click())], 'a');
step('and one by the middle button', [at(1), ...click(' auxiliary')], 'a');
step('a link into a new window comes before the person, beside the page', [at(2), ...click()], 'd');
step('Ctrl+Tab goes on to the next', control('key Tab Tab 9'), 'b');
step('and to the one behind that', control('key Tab Tab 9'), 'c');
step('around the end', control('key Tab Tab 9'), 'a');
step('a click opens one window and no second', [at(3), ...click()], 'e');
step('Ctrl+W closes it, and who opened it comes back', command(key('KeyW', 87)), 'a');
step('a click on a tab', [tab(2, 4), ...click()], 'b');
step('its cross closes it', [`move ${8 + 3 * 260 - 14} 20`, ...click()], 'c');
step('a tab that is taken to the front', [tab(2, 3), 'press', `move ${8 + 2 * 260 + 100} 20`, `move ${8 + 260 + 100} 20`, `move 100 20`, 'release'], 'c');
step('the first by Ctrl+1', command(key('Digit2', 50), key('Digit1', 49)), 'c');
step('the last by Ctrl+9', command(key('Digit9', 57)), 'd');
step('the middle button closes one behind the person', [tab(0, 3), ...click(' auxiliary')], 'd');
step('a new one, and an address in it', [...command(key('KeyT', 84)), 'wait 300', ...go(`127.0.0.1:${port}/b`).slice(3)], 'b');
step('closed, the person is where they were', command(key('KeyW', 87)), 'd');
step('a title that the toolbar has no letters of', [...command(key('Digit1', 49)), 'wait 500', at(4), ...click()], '\u{4e2d}');
step('the last ones closed', [...command(key('KeyW', 87)), 'wait 300', ...command(key('KeyW', 87))], 'd');
lines.push(...command(key('KeyW', 87)), 'wait 60000');
const script = join(dir, 'script');
writeFileSync(script, lines.join('\n') + '\n');
const last = await hostSession(args, `http://127.0.0.1:${port}/a`, { done: () => false, ms: 100000, extra: ['--scripted-window', script] });
server.close();

const seen = rows.map(([what, file, page]) => {
  if (!existsSync(file)) return [what, false, 'no picture'];
  const bytes = readFileSync(file), [head, width] = /^P6\s(\d+)\s\d+\s255\s/.exec(bytes.subarray(0, 40).toString('latin1'));
  const pixel = (x, y) => bytes.subarray(head.length + 3 * (y * Number(width) + x)).subarray(0, 3).toString('hex');
  if (args.pictures) copyFileSync(file, join(args.pictures, file.split(/[\\/]/).at(-1)));
  const color = pixel(700, TOP + 600), found = Object.keys(COLORS).find((name) => COLORS[name] === color);
  return [what, found === page, `${found ?? color}, and it is to be ${page}`];
});
rmSync(dir, { recursive: true, force: true });
const wanted = ['a', 'b', 'c', 'd', 'e', 'b', '\u{4e2d}'];
seen.push(['the server was asked for each once', JSON.stringify(asked) === JSON.stringify(wanted), asked.join(', ')]);
const states = { a: 'visible hidden visible', b: 'hidden visible hidden', c: 'hidden visible hidden', d: 'visible hidden visible', e: 'visible' };
for (const [name, known] of Object.entries(states)) {
  const own = seen_as.filter((of) => of.startsWith(name + ' ')).map((of) => of.slice(2)).join(' ');
  seen.push([`${name} knows whether it is seen`, own.startsWith(known), own]);
}
seen.push(['the window closes with the last tab', /@PROFILERELEASED/.test(last.text) && last.code === '0', `status ${last.code}`]);
if (args.log) writeFileSync(args.log, last.text);
report(seen, last);
