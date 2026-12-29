// The address bar with no screen: apiclient-host --scripted-window goes to addresses and searches for words, by what it proposes from the
// history, by the keys and the pointer; then the list of the history, and in the sessions after that on the profile the tabs and windows of the one before. What the
// server was asked, and for a search the address that nobody answers, say where each act led; a server at the name that
// is half typed would hear of it. host/src/{suggestions,text_edit,history_page,
// session_store}.rs have the rules.
//
//   node testing/window_omnibox_native.mjs --host <apiclient-host> [--log <file>]
"use strict";
import { spawn } from 'node:child_process';
import { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { hostArguments, killsLate, report } from './host_session.mjs';
import { ADDRESS as BAR, BACK, IS_MAC, TOP, click, command } from './window_places.mjs';

const args = hostArguments('window_omnibox_native.mjs', ['host'], ' [--log <file>]');
const TITLES = { '/': 'home', '/first': 'one page of words', '/second': 'another', '/third': 'one more' };
const MANY = `<!doctype html><title>many</title><script>onload = () => setTimeout(() => {
  for (let i = 0; i < 10000; i++) document.title = 'title ' + i;
  for (let i = 0; i < 10000; i++) { history.pushState(i, '', '/many?' + i); document.title = 'title of ' + i; }
  setTimeout(() => fetch('/done'), 500); }, 0);</script>`;
let log = [], all = '';
const server = createServer((req, res) => {
  if (req.url !== '/favicon.ico') log.push(`GET ${req.url}`);
  res.writeHead(TITLES[req.url] ? 200 : 404, { 'Content-Type': 'text/html' });
  if (req.url === '/many') return res.end(MANY);
  res.end(`<!doctype html><title>${TITLES[req.url] ?? 'none'}</title><p>${req.url}`);
});
await new Promise((r) => server.listen(0, '127.0.0.1', r));
const port = server.address().port, own = `localhost:${port}`;

const key = (name, code, number, text = '') => `key ${name} ${code} ${number} ${text}`.trim();
const type = (text) => [...text].map((c) => (c === ' ' ? key('\\s', 'Space', 32, '\\s') : key(c, 'Unidentified', 0, c)));
const held = (name, number, ...does) => [`down ${name} ${name}Left ${number}`, ...does, `up ${name} ${name}Left ${number}`];
const control = (...does) => held('Control', 17, ...does), shift = (...does) => held('Shift', 16, ...does);
const letter = (c) => key(c, `Key${c.toUpperCase()}`, c.toUpperCase().charCodeAt(0));
// Those that Chrome for Mac has keys of its own for.
const option = (...does) => held('Alt', 18, ...does), WORD = IS_MAC ? option : control;
const SEARCH = IS_MAC ? command(...option(letter('f'))) : control(letter('k')), HISTORY = IS_MAC ? command(letter('y')) : control(letter('h'));
const ENTER = key('Enter', 'Enter', 13, '\\r'), DOWN = key('ArrowDown', 'ArrowDown', 40), ESCAPE = key('Escape', 'Escape', 27);
// A press soon after another there would be the second of two.
const ADDRESS = ['wait 600', ...BAR, ...command(letter('a'))];
const enter = (text) => [...ADDRESS, ...type(text), ENTER];
/* The rows of what is proposed, and those of the list of the history, which a window of 1200 pixels has. */
const proposed = (row) => click(300, 103 + 36 * row), listed = (row, x = 320) => click(x, TOP + 231 + 35 * row);
const before = control(...shift(key('Tab', 'Tab', 9)));
const looks = (words) => new RegExp(`google\\.com/search\\?q=${words}"`);

const rows = [];
/** A session on the profile: each step has a name, what the person does, and what that leads to, as an expression over the log. One that is
 *  `killed` has no end of its own, as with a machine that goes down. */
async function session(profile, seed, steps, killed = false) {
  const env = Object.fromEntries(Object.entries(process.env).filter(([k]) => !/^https?_proxy$/i.test(k)));
  const host = spawn(args.host, ['--user-data-dir', profile, '--host-resolver-rules', 'MAP * 127.0.0.1', '--disable-solver', '--scripted-window', '-', '--window-size=1200,800', '--seed', seed], { stdio: ['pipe', 'ignore', 'pipe'], env });
  let last = '';
  host.stderr.on('data', (d) => {
    const lines = (last + d).split('\n');
    last = lines.pop();
    all += lines.join('\n') + '\n';
    log.push(...lines.filter((l) => /@ERRORDOCUMENT|@OPENED|@CLOSED|panicked/.test(l)));
  });
  host.stdin.on('error', () => { /* it ended, which `close` reads */ });
  const ended = new Promise((r) => host.on('close', (code, signal) => r(signal ?? String(code))));
  const nap = (t) => new Promise((r) => setTimeout(r, t));
  for (const [what, acts, wanted, never] of steps) {
    host.stdin.write([...acts, ''].join('\n'));
    for (const end = Date.now() + 8000; !wanted.test(log.join('\n')) && Date.now() < end;) await nap(50);
    // What it is not to lead to would come in this time.
    await nap(300);
    const said = log.join('\n');
    rows.push([what, wanted.test(said) && !never?.test(said), said.replaceAll('\n', ', ').slice(0, 300)]);
    log = [];
  }
  if (killed) {
    // SessionService's kSaveDelay has gone by then.
    await nap(3500);
    host.kill('SIGKILL');
    await ended;
    return;
  }
  host.stdin.write('close\n');
  const stop = killsLate(host, 15000);
  const code = await ended;
  clearTimeout(stop);
  rows.push(['the session ends with status 0', code === '0', `status ${code}`]);
}

const profile = mkdtempSync(join(tmpdir(), 'window-omnibox-'));
await session(profile, `http://${own}/`, [
  ['the first page', ['drawn'], /GET \/$/],
  ['a typed address, for which a press selects the one that is there', [...BAR, ...type(`${own}/first`), ENTER], /GET \/first/],
  ['words are asked an engine for first', enter('two words'), /^$/],
  ['Escape sends nothing', [ESCAPE], /^$/],
  ['the first row is an engine, which looks for them', [ENTER, 'wait 300', ...proposed(0)], looks('two\\+words')],
  ['and from then on Enter does', enter('three words'), looks('three\\+words')],
  ['a host goes on as it was typed before', enter('localh'), /GET \/$/, /google/],
  ['but not once the rest is taken away', [...ADDRESS, ...type('localh'), key('Backspace', 'Backspace', 8), ENTER], looks('localh')],
  ['a word of a title finds the page', [...ADDRESS, ...type('one words'), DOWN, ENTER], /GET \/first/],
  ['and so does the pointer', [...enter(`${own}/second`), 'wait 500', ...ADDRESS, ...type('one words'), 'wait 200', ...proposed(1)], /GET \/second\nGET \/first/],
  ['Escape gives back what was typed', [...ADDRESS, ...type('one words'), DOWN, ESCAPE, ENTER], looks('one\\+words')],
  ['a word of the address is chosen by two presses', [...enter(`${own}/first`), 'wait 500', ...ADDRESS, 'wait 600', ...click(700, TOP - 22), 'press', 'release', ...type('third'), ENTER], /GET \/first\nGET \/third/],
  ['and with Shift by a key', [...ADDRESS, ...shift(key('ArrowLeft', 'ArrowLeft', 37)), 'wait 600', ...click(700, TOP - 22), ...WORD(...shift(key('ArrowLeft', 'ArrowLeft', 37))), ...type('second'), ENTER], /GET \/second/],
  ['Ctrl+Z gives back what was there', [...ADDRESS, ...type('x'), ...command(letter('z')), ENTER], /GET \/second/],
  // The page has the key first, and what is typed before it gave that back.
  ['Ctrl+K looks for an address too', [...SEARCH, 'wait 300', ...type('foo.test'), ENTER], looks('foo\\.test')],
  ['Ctrl+E too', [...IS_MAC ? SEARCH : control(letter('e')), ...type('foo.test'), ENTER], looks('foo\\.test')],
  ['the list of the history leads to a page', [...enter(`${own}/first`), 'wait 700', ...HISTORY, 'wait 200', 'drawn', 'wait 800', ...listed(0)], /GET \/first\nGET \/first/],
  ['a row of it that is taken away is proposed no more', [...HISTORY, 'wait 200', 'drawn', 'wait 800', ...listed(0, 990), 'wait 500', ...ADDRESS, ...type('one words'), DOWN, ENTER], looks('one\\+words')],
  ['what is typed goes nowhere before Enter', [...ADDRESS, ...type(`${own}/none`), 'wait 500', ESCAPE, ESCAPE], /^$/],
  ['a file is no address of this browser and no search', enter('/etc/passwd'), /^$/],
  ['neither is a page of its own', enter('panel.invalid'), /^$/],
  ['Ctrl+K has another engine chosen', [...SEARCH, 'wait 500', ...proposed(2), 'wait 300', ...type('words'), ENTER], /duckduckgo\.com\/\?q=words"/],
  ['Remove all, asked once more, leaves nothing', [...HISTORY, 'wait 200', 'drawn', 'wait 800', ...click(225, TOP + 149), 'wait 800', ...click(228, TOP + 205), 'wait 500', ...ADDRESS, ...type('one more'), DOWN, ENTER], /duckduckgo\.com\/\?q=one\+more"/],
  ['a tab of its own', [...command(letter('t')), ...type(`${own}/second`), ENTER, 'wait 500', ...enter(`${own}/third`)], /GET \/second\nGET \/third/],
]);
await session(profile, `http://${own}/`, [
  ['the next session', ['drawn'], /GET \/$/],
  ['Ctrl+Shift+T has the tabs of the last one, of which one loads', command(...shift(letter('t'))), /^GET \/third$/],
  ['and the others once they are seen', [...before, 'wait 500', ...before, 'wait 500', ...before], /^(?=[^]*q=one\+more)(?=[^]*q=words)(?=[^]*GET \/first)/],
  ['Back goes to where that tab was', [...before, 'wait 1000', ...BACK], /GET \/first\n.*q=foo\.test"/],
  ['the history is there', [...ADDRESS, ...type('another'), DOWN, ENTER], /GET \/second/],
  ['and its list leads to a page by the keys', [...HISTORY, 'wait 200', 'drawn', 'wait 800', ...Array(4).fill(key('Tab', 'Tab', 9)), ENTER], /^GET \/second$/],
  ['a second window', command(letter('n')), /@OPENED/],
  ['with a page of its own', ['window 2', ...enter(`${own}/third`)], /GET \/third/],
], true);
await session(profile, `http://${own}/`, [
  ['the session after that', ['drawn'], /GET \/$/],
  ['Ctrl+Shift+T has both windows, each with one page that loads', command(...shift(letter('t'))), /^(?=[^]*GET \/second)(?=[^]*GET \/third)(?=[^]*window 2] @OPENED)/, /google|GET \/first/],
  ['one of them closes', ['window 2', 'close', 'window 1'], /window 2] @CLOSED/],
]);
/* A record of the file is its length in four bytes, sixteen of its own and so many more. */
const records = () => { const file = readFileSync(join(profile, 'Default', 'History')); let count = 0; for (let at = 0; at < file.length; at += 20 + file.readUInt32LE(at)) count++; return count; };
const earlier = records();
await session(profile, `http://${own}/many`, [['a page that has the history keep all that it can', ['drawn'], /GET \/done/]]);
const kept = records();
rows.push(['has ten visits kept and ten titles for each', kept > 1 && kept <= earlier + 110, `${earlier} records, and ${kept} behind it`]);
const shown = ['History', 'Session', 'Session.last'].filter((name) => existsSync(join(profile, 'Default', name)));
const open = shown.filter((name) => /localhost|first/.test(readFileSync(join(profile, 'Default', name), 'latin1')));
rows.push(['no address can be read in its files', shown.length > 1 && !open.length, `${shown} were read, and ${open.length} have one`]);
server.close(); server.closeAllConnections();
if (args.log) writeFileSync(args.log, all);
rmSync(profile, { recursive: true, force: true, maxRetries: 20, retryDelay: 100 });
report(rows);
