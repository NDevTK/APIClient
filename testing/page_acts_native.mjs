// What a person does in a page, with no screen: the pointer goes over a box, clicks a button, ticks a box, types into a form and sends it
// with Enter, turns the wheel over a list and over the page, and clicks a link. The rows compare what the page's listeners ask the server for, and the colours of the window's
// pictures, with what Chrome does.
//
//   node testing/page_acts_native.mjs --host <apiclient-host> [--pictures <dir>] [--log <file>]
"use strict";
import { spawn } from 'node:child_process';
import { copyFileSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { hostArguments, killsLate, report } from './host_session.mjs';
import { TOP } from './window_places.mjs';

const args = hostArguments('page_acts_native.mjs', ['host'], ' [--pictures <dir>] [--log <file>]');
const PAGE = `<!doctype html><title>acts</title><style>body { margin: 0; height: 3000px; background: #ffffff }
div, button, label, a { position: absolute; left: 0; width: 100px; height: 50px; border: 0; margin: 0 }
#bar { position: fixed; left: 300px; top: 0; background: #0000c8 }
#over { top: 0; background: #c80000 } #over:hover { background: #00c800 }
button { top: 60px } label { top: 120px } #list { top: 180px; overflow: auto } #list p { height: 400px; margin: 0; background: #c8c800 } #list p + p { background: #00c8c8 }
form { position: absolute; left: 150px; top: 60px; margin: 0 } a { top: 1000px; background: #c800c8 }</style>
<div id=bar></div><div id=over></div><button>button</button><label><input type=checkbox>tick</label><form><input name=q style="width:100px;height:30px;box-sizing:border-box"></form><div id=list><p><p></div><a href="/next">link</a>
<script>const tell = (what) => fetch('/' + what); let timer;
over.onmouseenter = () => tell('enters'); over.onmouseleave = () => tell('leaves');
document.querySelector('button').onclick = (event) => tell('clicked?' + [event.clientX, event.clientY, event.detail, event.isTrusted, document.activeElement.localName]);
document.querySelector('input').onchange = (event) => tell('ticked?' + event.target.checked);
document.forms[0].onsubmit = (event) => { event.preventDefault(); tell('sent?' + new URLSearchParams(new FormData(event.target))); };
const at = () => { clearTimeout(timer); timer = setTimeout(() => tell('scrolled?' + [scrollY, list.scrollTop]), 300); };
addEventListener('scroll', at); list.onscroll = at;</script>`;
const asked = [];
const server = createServer((req, res) => {
  if (req.url !== '/favicon.ico') asked.push(req.url);
  const page = { '/': PAGE, '/next': '<!doctype html><title>next</title><p>next' }[req.url];
  res.writeHead(200, { 'Content-Type': page ? 'text/html' : 'text/plain' });
  res.end(page ?? '');
});
await new Promise((r) => server.listen(0, '127.0.0.1', r));
const dir = mkdtempSync(join(tmpdir(), 'window-'));
// The page begins below the two lines of the title and the toolbar.
const to = (x, y) => `move ${x} ${TOP + y}`, seen = (name) => `picture ${join(dir, name + '.ppm')}`;
const script = join(dir, 'script');
writeFileSync(script, ['wait 3000', to(50, 25), 'wait 700', seen('over'), to(50, 85), 'wait 500', seen('left'), 'press', 'release', 'wait 500',
  to(5, 130), 'press', 'release', 'wait 500', to(200, 75), 'press', 'release', ...['h', 'e', 'y'].map((c) => `key ${c} Key${c.toUpperCase()} ${c.toUpperCase().charCodeAt()} ${c}`),
  'key Backspace Backspace 8', 'key Enter Enter 13 \\r', 'wait 500', to(50, 200), 'wheel 0 420', 'wait 1000', seen('list'), ...Array(3).fill(['wheel 0 200', 'wait 60']).flat(), 'wait 1000', to(500, 300), 'wheel 0 500', 'wheel 0 450', 'wait 1500',
  seen('scrolled'), to(50, 70), 'wait 200', 'press', 'release', 'wait 2000', 'close', ''].join('\n'));
const env = Object.fromEntries(Object.entries(process.env).filter(([k]) => !/^https?_proxy$/i.test(k)));
const host = spawn(args.host, ['--user-data-dir', join(dir, 'profile'), '--host-resolver-rules', 'MAP * 127.0.0.1', '--scripted-window', script,
  '--seed', `http://127.0.0.1:${server.address().port}/`], { stdio: ['ignore', 'pipe', 'pipe'], env });
let text = '';
host.stdout.on('data', (d) => { text += d; });
host.stderr.on('data', (d) => { text += d; });
const stop = killsLate(host, 60000);
const code = await new Promise((r) => host.on('close', (c, signal) => r(signal ?? c)));
clearTimeout(stop);
server.close();
if (args.log) writeFileSync(args.log, text);
function pixel(name, x, y) {
  const bytes = readFileSync(join(dir, name + '.ppm')), [head, width] = /^P6\s(\d+)\s\d+\s255\s/.exec(bytes.subarray(0, 40).toString('latin1'));
  const at = head.length + 3 * ((TOP + y) * Number(width) + x);
  return bytes.subarray(at, at + 3).toString('hex');
}
const colors = { over: pixel('over', 90, 40), left: pixel('left', 90, 40), list: pixel('list', 50, 200), link: pixel('scrolled', 90, 90), bar: pixel('scrolled', 350, 25) };
if (args.pictures) for (const name of ['over', 'left', 'list', 'scrolled']) copyFileSync(join(dir, name + '.ppm'), join(args.pictures, `acts-${name}.ppm`));
rmSync(dir, { recursive: true, force: true });
const cursors = [...text.matchAll(/^\[window\] @CURSOR (.*)$/gm)].map((of) => of[1]);
const has = (...all) => all.every((one) => asked.includes(one));
report([
  ['the session ends with status 0', code === 0, `status ${code}`],
  ['a box under the pointer hears of it and is drawn as :hover says', has('/enters', '/leaves') && colors.over === '00c800' && colors.left === 'c80000', `${colors.over}, ${colors.left}`],
  ['a click is where the pointer is, and the button has the focus', has('/clicked?50,85,1,true,button'), asked.filter((of) => of.startsWith('/clicked')).join(' ')],
  ['a click ticks a box', has('/ticked?true'), ''],
  ['what is typed stands in the field, and Enter sends the form', has('/sent?q=he'), asked.filter((of) => of.startsWith('/sent')).join(' ')],
  ['the wheel over a list turns that and not the page', has('/scrolled?0,420') && colors.list === '00c8c8', `${asked.filter((of) => of.startsWith('/scrolled')).join(' ')}, ${colors.list}`],
  ['a wheel that is turned on goes on with the list, also at its end', has('/scrolled?0,750') && !asked.some((of) => /scrolled\?(?!0,|950,)\d+,7/.test(of)), asked.filter((of) => of.startsWith('/scrolled')).join(' ')],
  ['the page hears how far the wheel took it, and what is fixed stays', has('/scrolled?950,750') && colors.link === 'c800c8' && colors.bar === '0000c8', `${colors.link}, ${colors.bar}`],
  ['the pointer looks as the page has it', JSON.stringify(cursors) === JSON.stringify(['text', 'default', 'pointer', 'default']), cursors.join(', ')],
  ['a click on a link goes there', asked.at(-1) === '/next', asked.join(' ')],
]);
