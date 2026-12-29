// What a person does in the window, one act a row, for each line of docs/spec/host.md "What a person does in the window": each row opens a
// page of its own in a window with no screen, does it as a person would, and compares what the page, the server and the window came to with
// what Chrome does there. A row that does not hold yet says with `lacks` what is missing, and fails once it holds, so that the word goes.
//
//   node testing/window_acts_native.mjs --host <apiclient-host> [--only <a part of a row's name>]
"use strict";
import { spawn } from 'node:child_process';
import { mkdtempSync, rmSync } from 'node:fs';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { createInterface } from 'node:readline';
import { hostArguments, killsLate } from './host_session.mjs';
import { ADDRESS, IS_MAC, RELOAD, TOP, command, type } from './window_places.mjs';

const args = hostArguments('window_acts_native.mjs', ['host'], ' [--only <name>]');
const KINDS = ['copy', 'cut', 'paste', 'contextmenu', 'auxclick', 'dblclick', 'dragstart', 'drop', 'click', 'change', 'input', 'fullscreenchange', 'keydown'];
const PAGE = (body) => `<!doctype html><title>acts</title><style>body { margin: 0; font: 16px/20px monospace } #p, .at { position: absolute; margin: 0 }
#p { left: 20px; top: 20px } .a { left: 20px; top: 80px } .b { left: 320px; top: 80px } #tall { height: 3000px }</style>
<p id=p>alpha beta gamma delta</p><div id=tall></div>${body}<script>
let said = Promise.resolve();
const tell = (...what) => { said = said.then(() => fetch('/told', { method: 'POST', body: what.join(' ') })); };
for (const kind of ${JSON.stringify(KINDS)}) addEventListener(kind, (e) => tell(kind, e.key ?? ''));
const selected = () => { const of = document.activeElement; let own = ''; try { own = of.value.slice(of.selectionStart, of.selectionEnd); } catch {} return own || getSelection().toString(); };
addEventListener('scroll', () => tell('scroll', scrollX > 0 ? 'across' : 'down'), true);
document.addEventListener('selectionchange', () => tell('selected', selected()));
document.addEventListener('visibilitychange', () => tell(document.visibilityState));
addEventListener('resize', () => tell('resize', innerWidth, devicePixelRatio));
tell('ready');
</script>`;

const at = (x, y) => `move ${x} ${y + TOP}`;
const click = (x, y, button = '') => [at(x, y), `press ${button}`.trim(), `release ${button}`.trim()];
const drag = (...places) => [at(...places[0]), 'press', ...places.slice(1).map((of) => at(...of)), 'release'];
const key = (name, code = name, number = 0, text = '') => `key ${name} ${code} ${number} ${text}`.trim();
const held = (name, number, ...does) => [`down ${name} ${name}Left ${number}`, ...does, `up ${name} ${name}Left ${number}`];
const control = (letter) => command(key(letter, `Key${letter.toUpperCase()}`, letter.toUpperCase().charCodeAt(0)));
const shift = (...does) => held('Shift', 16, ...does);
const TEXT = [30, 30], END = [205, 30];
const FIELD = '<input id=i class="at a" style="width: 200px; font: 16px monospace" value="one two">';
const FAR = '<iframe id=far class="at b" style="width: 300px; height: 200px; border: 0"></iframe><script>far.src = `http://other.test:${location.port}/far`</script>';
const EDITED = '<div id=e class="at a" contenteditable style="width: 200px; height: 40px">edit</div>';

// The name, what is in the page, what the person does, and what has to be told or asked for, as an expression over all that was, a line each.
const ROWS = [
  ['a click', '<button class="at a">go</button>', click(30, 90), /told click/],
  ['the wheel', '', [at(300, 300), 'wheel 0 100'], /told scroll down/],
  ['the wheel with Shift', '<div style="width: 5000px; height: 1px"></div>', [at(300, 300), ...shift(IS_MAC ? 'wheel 100 0' : 'wheel 0 100')], /told scroll across/],
  ['the thumb of the window', '', drag([1270, 40], [1270, 200]), /told scroll down/],
  ['the track of the window', '', click(1270, 500), /told scroll down/],
  ['the thumb of a box', '<div class="at b" style="width: 200px; height: 150px; overflow: auto"><div style="height: 900px"></div></div>', drag([512, 110], [512, 150]), /told scroll/],
  ['the thumb of a frame of another site, with the pointer out of it', FAR, drag([612, 105], [612, 130], [900, 200]), /told scroll down/],
  ['a link in a tab of its own', '<a class="at a" href="/two" target=_blank>link</a>', click(30, 90), /GET \/two/],
  ['a link by the middle button', '<a class="at a" href="/two">link</a>', click(30, 90, 'auxiliary'), /GET \/two/],
  ['a drag in the page', '<div id=d draggable=true class="at a">drag</div><div class="at b" ondragover="event.preventDefault()">drop</div>', drag([30, 90], [60, 90], [200, 90], [340, 90], [342, 90]), /told drop/],
  ['a selection by a drag', '', drag(TEXT, [100, 30], END), /told selected \S+ beta/],
  ['a word by a double click', '', [...click(...TEXT), 'press', 'release'], /told selected alpha\s*$/m],
  ['a line by three clicks', '', [...click(...TEXT), 'press', 'release', 'press', 'release'], /told selected alpha beta gamma delta/],
  ['all by Ctrl+A', '', [...click(300, 300), ...control('a')], /told selected alpha/],
  ['a selection beyond the edge', '<p class=at style="top: 1500px">far</p>', [at(...TEXT), 'press', at(100, 30), at(100, 900), 'wait 800', 'release'], /told scroll/],
  ['a copy', '', [...drag(TEXT, [100, 30], END), ...control('c')], /told copy/],
  ['a selection in a field', FIELD, drag([25, 90], [60, 90], [120, 90]), /told selected one/],
  ['a selection by Shift and an arrow', FIELD, [...click(180, 90), ...shift(key('ArrowLeft', 'ArrowLeft', 37))], /told selected o/],
  ['a copied address in the address bar', "<p id=to class='at a'></p><script>to.textContent = `http://127.0.0.1:${location.port}/two`</script>",
    [...click(60, 90), 'press', 'release', 'press', 'release', ...control('c'), ...ADDRESS, ...control('v'), key('Enter', 'Enter', 13, '\\r')], /GET \/two/],
  ['a cut and a paste', FIELD, [...click(180, 90), ...control('a'), ...control('x'), ...control('v')], /told paste[^]*told input/],
  ['a link in a tab of its own by the menu', '<a class="at a" href="/two">link</a>', [...click(30, 90, 'secondary'), 'wait 800', ...click(60, 109)], /GET \/two/],
  ['the address of a link by the menu', '<a class="at a" href="/two">link</a>', [...click(30, 90, 'secondary'), 'wait 800', ...click(60, 186), 'wait 200', ...ADDRESS, ...control('v'), key('Enter', 'Enter', 13, '\\r')], /GET \/two/],
  ['a copy by the menu', '', [...drag(TEXT, [100, 30], END), ...click(100, 30, 'secondary'), 'wait 800', ...click(130, 49)], /told copy/],
  ['a paste by the menu', FIELD, [...click(180, 90), ...control('a'), ...control('c'), 'wait 200', ...click(60, 90, 'secondary'), 'wait 800', ...click(90, 169)], /told paste[^]*told input/],
  ['the page once more by the key of the menu', '', [...click(300, 300), key('ContextMenu', 'ContextMenu', 93), 'wait 300', key('ArrowUp', 'ArrowUp', 38), key('Enter', 'Enter', 13)], /GET \/page[^]*GET \/page/],
  ['words found in the page', '<p class=at style="top: 1500px">far</p>', [...click(300, 300), ...control('f'), ...type('far'), 'wait 300', key('Escape', 'Escape', 27)], /told scroll down[^]*told selected far/],
  ['their next place by a key', '<p class=at style="top: 1500px">beta</p>', [...click(10, 5), ...control('f'), ...type('beta'), 'wait 300', ...IS_MAC ? control('g') : [key('F3', 'F3', 114)], 'wait 300'], /told scroll down/],
  ['typing in a field', FIELD, [...click(180, 90), key('x', 'KeyX', 88, 'x')], /told input/],
  ['undoing in a field', FIELD, [...click(180, 90), key('x', 'KeyX', 88, 'x'), ...control('z')], /told input[^]*told input/],
  ['a cut and a paste in what is edited', EDITED, [...click(40, 90), ...control('a'), ...control('x'), ...control('v')], /told input[^]*told paste[^]*told input/],
  ['typing in what is edited', EDITED, [...click(40, 90), key('x', 'KeyX', 88, 'x')], /told input/],
  // The browser has a use for the key where a page has none, which is a box that would have the next one.
  ['italics by Ctrl+I in what is edited', EDITED.replace('contenteditable', 'contenteditable oninput="tell(event.inputType)"'), [...click(40, 90), ...control('a'), ...control('i'), key('x', 'KeyX', 88, 'x')], /told formatItalic[^]*told insertText/],
  ['a select by the pointer', '<select class="at a" size=1><option>first<option>second</select>', [...click(30, 90), 'wait 300', key('ArrowDown', 'ArrowDown', 40), key('Enter', 'Enter', 13, '\\r')], /told change/],
  ['an answer to a question', '<button class="at a" onclick="tell(\'answer\', confirm(\'?\'))">ask</button>', [...click(30, 90), 'wait 800', key('Enter', 'Enter', 13)], /told answer true/],
  ['full screen', '<button class="at a" onclick="document.documentElement.requestFullscreen()">full</button>', click(30, 90), /told fullscreenchange/],
  ['reloading by the button', '', RELOAD, /GET \/page[^]*GET \/page/],
  ...IS_MAC ? [] : [['reloading by F5', '', [key('F5', 'F5', 116)], /GET \/page[^]*GET \/page/]],
  ['reloading by Ctrl+R', '', control('r'), /GET \/page[^]*GET \/page/],
  ['going back by a key', '<a class="at a" href="/two">link</a>', [...click(30, 90), 'wait 500', ...IS_MAC ? command(key('ArrowLeft', 'ArrowLeft', 37)) : held('Alt', 18, key('ArrowLeft', 'ArrowLeft', 37))], /GET \/two[^]*GET \/page/],
  ['the address by a key', '', [...click(300, 300), ...control('l'), key('End', 'End', 35), key('x', 'KeyX', 88, 'x'), key('Enter', 'Enter', 13)], /GET \/pagex/],
  ['another tab by its number', '<a class="at a" href="/two" target=_blank>link</a>', [...click(30, 90), 'wait 500', ...command(key('1', 'Digit1', 49))], /told hidden[^]*told visible/],
  ['the whole screen by F11', '', [key('F11', 'F11', 122)], /told resize 1280 \S+$/m],
  ['a load stopped by Escape', '<a class="at a" href="/slow">link</a>', [...click(30, 90), 'wait 500', key('Escape', 'Escape', 27)], /gone \/slow/],
  // What the browser says stands over the page, and nothing else is there.
  ['the address of a link under the pointer', '<a class="at a" href="/two">link</a>', [`look 0 ${TOP + 790} 200 25`, at(30, 90)], /^changed/m],
  ['the title of an element where the pointer rests', '<p class="at b" title="a word&#10;and more">text</p>', [`look 330 ${TOP + 112} 60 30`, at(325, 88), 'wait 300'], /^changed/m],
  ['larger by a key', '', command(key('=', 'Equal', 187)), /told resize \d+ 1\.1/],
  ['the last tab opened again', '<a class="at a" href="/two" target=_blank>link</a>', [...click(30, 90), 'wait 500', ...control('w'), ...command(...shift(key('T', 'KeyT', 84)))], /GET \/two[^]*GET \/two/],
];

/** Runs one row: whether it came to what it has to within a while, and all that was told. */
async function run([, body, does, wanted, lacks]) {
  const all = [];
  const server = createServer((req, res) => {
    if (req.url === '/favicon.ico') { res.writeHead(404); return res.end(); }
    if (req.url === '/slow') { all.push('GET /slow'); return res.on('close', () => all.push('gone /slow')); }
    let told = '';
    req.on('data', (d) => { told += d; }).on('end', () => all.push(req.url === '/told' ? `told ${told}` : `${req.method} ${req.url}`));
    res.writeHead(200, { 'Content-Type': 'text/html', 'Cache-Control': 'no-store' });
    res.end(req.url === '/page' ? PAGE(body) : req.url === '/far' ? PAGE('') : '<!doctype html><title>two</title>two');
  });
  await new Promise((r) => server.listen(0, '127.0.0.1', r));
  const profile = mkdtempSync(join(tmpdir(), 'window-'));
  const env = Object.fromEntries(Object.entries(process.env).filter(([k]) => !/^https?_proxy$/i.test(k)));
  const host = spawn(args.host, ['--user-data-dir', profile, '--host-resolver-rules', 'MAP * 127.0.0.1', '--disable-solver', '--scripted-window', '-', '--window-size=1280,900',
    '--seed', `http://127.0.0.1:${server.address().port}/page`], { env, stdio: ['pipe', 'ignore', 'pipe'] });
  let text = '';
  host.stderr.on('data', (d) => { text += d; });
  // A line comes in several pieces.
  createInterface({ input: host.stderr }).on('line', (line) => { if (line.startsWith('[window] @CHANGED')) all.push('changed'); });
  const ended = new Promise((r) => host.on('close', r));
  const nap = (t) => new Promise((r) => setTimeout(r, t));
  const until = async (done, ms) => { for (const end = Date.now() + ms; !done() && Date.now() < end;) await nap(50); return done(); };
  const put = (line) => host.stdin.write(`${line}\n`);
  const is_ready = await until(() => all.filter((of) => of === 'told ready').length === (body.includes(FAR) ? 2 : 1), 20000);
  all.splice(0, all.length, 'GET /page');
  // A press before the first picture of a page is no press on it.
  put('drawn');
  for (const line of does) { put(line); put('wait 40'); }
  const holds = await until(() => wanted.test(all.join('\n')), lacks ? 3000 : 10000);
  put('close');
  const stop = killsLate(host, 10000);
  await ended;
  clearTimeout(stop);
  server.close(); server.closeAllConnections();
  rmSync(profile, { recursive: true, force: true });
  return { holds, is_ready, all, crash: /panicked at[^\n]*/.exec(text)?.[0] };
}

const rows = [];
for (const row of ROWS.filter(([name]) => name.includes(args.only ?? ''))) {
  const [name, , , , lacks] = row, { holds, is_ready, all, crash } = await run(row);
  const is_well = is_ready && !crash && holds === !lacks;
  const said = crash ?? (!is_ready ? 'the page did not run' : lacks ? (holds ? `it holds: take "${lacks}" away` : `lacks ${lacks}`) : all.slice(1).join('; ').slice(0, 300));
  rows.push([name, is_well, said]);
  console.log(`  ${is_well ? 'PASS' : 'FAIL'} ${name} (${said})`);
}
const count = (of) => rows.filter(of).length;
console.log(`${count(([, , said]) => !said.startsWith('lacks'))} of ${rows.length} acts are there`);
process.exit(rows.every(([, is_well]) => is_well) ? 0 : 1);
