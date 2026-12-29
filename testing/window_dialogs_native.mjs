// What a page asks the person in its window, with no screen: apiclient-host --scripted-window answers alert(), confirm() and prompt() by the
// buttons and by keys, those of a frame of another origin too, and leaves a page that asks without end in each way that there is, without an
// answer. A page that wants the person to be asked before it is left has the zone ask, once they did something in it, and a script that does
// not end holds nobody. What the pages say to the server is what their scripts got; how Chrome 159 has it is in host/src/page_dialog.rs.
// `--pictures <dir>` keeps what the window showed, as PPM files.
//
//   node testing/window_dialogs_native.mjs --host <apiclient-host> [--pictures <dir>] [--log <file>]
"use strict";
import { copyFileSync, existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { hostArguments, hostSession, report } from './host_session.mjs';
import { RELOAD, TOP, command, go, tab as at } from './window_places.mjs';

const args = hostArguments('window_dialogs_native.mjs', ['host'], ' [--pictures <dir>] [--log <file>]');
// A click asks for the next one of a page; the colour is the page's own.
const PAGES = {
  asks: ['c80000', `const all = [() => alert('one\\ntwo'), () => confirm('sure?'), () => confirm('sure?'), () => prompt('name?', 'x'), () => prompt('name?', 'x'), () => prompt('', 'y'), () => { setTimeout(() => says('task'), 0); return confirm('and a task'); }];
onclick = () => says(String(all.shift()()));`],
  around: ['00c800', `document.body.insertAdjacentHTML('beforeend', '<iframe src="http://localhost:PORT/inner" style="position:absolute;left:0;top:100px;width:300px;height:300px;border:0"></iframe>')`],
  inner: ['0000c8', `onclick = () => says(String(confirm('of a frame')));`],
  endless: ['c8c800', `onclick = () => { for (let i = 0; ; i++) { const is = confirm('again ' + i); if (i < 3 && !location.hash) says(i + ' ' + is); } };`],
  alerts: ['c800c8', `onclick = () => { alert('stays'); says('goes on'); };`],
  plain: ['00c8c8', ''],
  form: ['805000', `onclick = () => { const f = document.createElement('form'); f.method = 'post'; f.action = '/posted'; f.innerHTML = '<input name=a value=b>'; document.body.append(f); f.submit(); };`],
  posted: ['008050', `onclick = () => { onbeforeunload = () => { setTimeout(() => location.reload(), 900); return 'x'; }; };`],
  picks: ['404040', `document.body.insertAdjacentHTML('beforeend', '<select style="position:absolute;left:600px;top:540px;width:200px;height:30px;background:#123456">' + '<option>one'.repeat(8) + '</select>');
onmousedown = () => { onmousedown = null; setTimeout(() => alert('over it'), 1500); };`],
  // The list of its select.
  list: ['123456', ''],
  guard: ['505050', `onbeforeunload = () => { navigator.sendBeacon('/is guard asked ' + confirm('not shown')); return 'x'; }; onclick = (e) => { if (e.clientX < 300) location = '/plain'; };`],
  spins: ['a0a0a0', `onbeforeunload = () => 'x'; onclick = () => { for (;;); };`],
};
const asked = [], said = [];
let port;
const server = createServer((req, res) => {
  const name = decodeURIComponent(req.url.slice(1));
  if (name === 'favicon.ico') { res.writeHead(404); return res.end(); }
  if (name.startsWith('is ')) { said.push(name.slice(3) + (name.includes('goes on') && existsSync(behind) ? ' late' : '')); return res.end(); }
  asked.push(req.method === 'POST' ? `${name} by a form` : name);
  const [color, script] = PAGES[name];
  res.writeHead(200, { 'Content-Type': 'text/html; charset=utf-8' });
  return res.end(`<!doctype html><title>${name}</title><body style="margin:0;background:#${color}"><script>const says = (what) => { const r = new XMLHttpRequest(); r.open('GET', '/is ${name} ' + what, false); r.send(); };
${script.replaceAll('PORT', port)}</script>`);
});
await new Promise((r) => server.listen(0, '127.0.0.1', r));
port = server.address().port;

const dir = mkdtempSync(join(tmpdir(), 'dialogs-')), rows = [], lines = [];
let count = 0;
/* What the person does, and the page that stands before them then, darker where a dialog does. */
const step = (what, acts, page, asks = false) => {
  const file = join(dir, `${count++}.ppm`);
  lines.push(`says ${what.replaceAll(' ', '-')}`, ...[acts].flat(), 'wait 900', `picture ${file}`);
  rows.push([what, file, page, asks]);
};
const click = (x, y) => [`move ${x} ${y}`, 'press', 'release'];
const key = (name, code, number) => `key ${name} ${code} ${number}`;
const letter = (of) => key(of, `Key${of.toUpperCase()}`, of.toUpperCase().charCodeAt(0));
const typed = (of) => `${letter(of)} ${of}`;
const ENTER = key('Enter', 'Enter', 13), ESCAPE = key('Escape', 'Escape', 27);
const tab = (place, tabs) => [at(place, tabs).on, 'press', 'release'];
const page = click(700, TOP + 650);
/* A button of a box with so many lines of text, and a field: how far its middle is below the page's top. */
const ok = (n, field) => click(700 + 225 - 20 - 34, TOP - 5 + 20 + 30 + 21 * n + (field ? 56 : 0) + 18 + 19);
const cancel = (n, field) => click(700 + 225 - 20 - 68 - 10 - 45, TOP - 5 + 20 + 30 + 21 * n + (field ? 56 : 0) + 18 + 19);
lines.push('wait 500', key('F12', 'F12', 123), 'wait 2500');
step('the page', [], 'asks');
step('an alert', page, 'asks', true);
step('is no button elsewhere', click(700, TOP + 400), 'asks', true);
step('is over by its button', ok(2), 'asks');
step('a confirm', page, 'asks', true);
step('is true by OK', ok(1), 'asks');
step('and false by Cancel', [...page, 'wait 900', ...cancel(1)], 'asks');
step('a prompt has what is written', [...page, 'wait 900', typed('a'), typed('b'), ENTER], 'asks');
step('and is null by Escape', [...page, 'wait 900', typed('a'), ESCAPE], 'asks');
step('and what stood there', [...page, 'wait 900', ...ok(1, true)], 'asks');
step('no task runs before the answer', [...page, 'wait 900', ENTER], 'asks');
step('a page with a frame', go(`127.0.0.1:${port}/around`), 'around');
step('that asks too', click(100, TOP + 200), 'around', true);
step('and is answered', ok(1), 'around');
step('a page that asks without end', [...go(`127.0.0.1:${port}/endless`), 'wait 900', ...page], 'endless', true);
step('asks again', ok(1), 'endless', true);
step('and is left for another tab', [...command(letter('t')), 'wait 300', ...go(`127.0.0.1:${port}/plain`).slice(3)], 'plain');
step('asks once more before the person', tab(0, 2), 'endless', true);
step('and is closed', command(letter('w')), 'plain');
step('another one', [...go(`127.0.0.1:${port}/endless#x`), 'wait 900', ...page], 'endless', true);
step('is loaded again', [...RELOAD, 'wait 900'], 'endless');
step('asks', page, 'endless', true);
step('and is left by an address', go(`127.0.0.1:${port}/alerts`), 'alerts');
step('an alert', page, 'alerts', true);
step('lets the page go on behind another tab', command(letter('t')), '');
const behind = rows.at(-1)[1];
step('is there when the person comes back', tab(0, 2), 'alerts', true);
step('and is over', ENTER, 'alerts');
step('a list that is open', [...go(`127.0.0.1:${port}/picks`), 'wait 900', ...click(700, TOP + 555)], 'list');
step('is closed by a dialog', ['wait 900'], 'picks', true);
step('and does not come back', ENTER, 'picks');
step('a page that is not to be left', [...go(`127.0.0.1:${port}/guard`), 'wait 900', ...RELOAD], 'guard');
step('asks once the person did something in it', [...page, ...RELOAD], 'guard', true);
step('stays by Cancel', cancel(1), 'guard');
step('asks before its own way to another', click(100, TOP + 650), 'guard', true);
step('stays by Escape', ESCAPE, 'guard');
step('asks before an address', go(`127.0.0.1:${port}/plain`), 'guard', true);
step('and is left by its button', ok(1), 'plain');
step('a page that came of a form', [...go(`127.0.0.1:${port}/form`), 'wait 900', ...page], 'posted');
step('asks before it is loaded again', RELOAD, 'posted', true);
step('stays as it is', ESCAPE, 'posted');
step('and sends the form again', [...RELOAD, 'wait 900', ENTER], 'posted');
step('asks before its tab closes, and then loads itself again', [...page, ...command(letter('w')), 'wait 1200'], 'posted', true);
step('puts no other box there by that', [ENTER, 'wait 900', ...command(letter('t'))], '');
step('asks before its tab closes', [...go(`127.0.0.1:${port}/guard`), 'wait 900', ...page, ...command(letter('w'))], 'guard', true);
step('and is left where the person says it twice', command(letter('w')), '');
step('asks before the window closes', [...go(`127.0.0.1:${port}/guard`), 'wait 900', ...page, 'wait 300', 'close'], 'guard', true);
step('and stays there', cancel(1), 'guard');
step('a page whose script does not end', [...go(`127.0.0.1:${port}/spins`), 'wait 900', ENTER, 'wait 900', ...page], 'spins');
step('is left without its answer', go(`127.0.0.1:${port}/guard`), 'guard');
lines.push(...page, 'wait 300', 'close', 'wait 900', 'close', 'wait 20000');
const script = join(dir, 'script');
writeFileSync(script, lines.flat().join('\n') + '\n');
const last = await hostSession(args, `http://127.0.0.1:${port}/asks`, { solves: true, done: () => false, ms: 180000, extra: ['--scripted-window', script] });
server.close();

const seen = rows.map(([what, file, page, asks]) => {
  if (!existsSync(file)) return [what, false, 'no picture'];
  const bytes = readFileSync(file), [head, width] = /^P6\s(\d+)\s\d+\s255\s/.exec(bytes.subarray(0, 40).toString('latin1'));
  const at = head.length + 3 * ((TOP + 600) * Number(width) + 700), color = bytes.subarray(at, at + 3).toString('hex');
  if (args.pictures) copyFileSync(file, join(args.pictures, file.split(/[\\/]/).at(-1)));
  const names = Object.keys(PAGES), dark = (of) => of.replace(/../g, (side) => (parseInt(side, 16) >> 1).toString(16).padStart(2, '0'));
  const found = names.find((name) => PAGES[name][0] === color) ?? (names.some((name) => dark(PAGES[name][0]) === color) ? `${names.find((name) => dark(PAGES[name][0]) === color)} with a dialog` : '');
  const wanted = asks ? `${page} with a dialog` : page;
  return [what, found === wanted, `${found || color}, and it is to be ${wanted || 'none'}`];
});
rmSync(dir, { recursive: true, force: true });
const wanted = ['asks undefined', 'asks true', 'asks false', 'asks ab', 'asks null', 'asks y', 'asks true', 'asks task', 'inner true', 'endless 0 true', 'endless 1 false', 'endless 2 false', 'alerts goes on',
  ...Array(8).fill('guard asked false')];
seen.push(['what the scripts got', JSON.stringify(said) === JSON.stringify(wanted), said.join(', ')]);
seen.push(['what was asked for', asked.join() === 'asks,around,inner,endless,plain,endless,endless,alerts,picks,guard,guard,plain,form,posted by a form,posted by a form,guard,guard,spins,guard', asked.join(', ')]);
seen.push(['the window closes once the person says it twice', /@PROFILERELEASED/.test(last.text) && last.code === '0', `status ${last.code}`]);
if (args.log) writeFileSync(args.log, last.text);
report(seen, last);
