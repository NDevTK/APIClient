// The corner that resizes a box (css-ui-4 §4.1 Changing the Box Size: the resize property): apiclient-host
// --scripted-window drags the corners of a loopback page's boxes, and each box's size, its style attribute and whether the
// press focused it are compared with what Chrome 159.0.8154.112 gives for the same drags.
//
//   node testing/element_resize_native.mjs --host <apiclient-host> --engine <qjs.cwasm> [--log <file>]
"use strict";
import { spawn } from 'node:child_process';
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';

const args = {};
for (let i = 2; i < process.argv.length; i += 2) args[process.argv[i].replace(/^--/, '')] = process.argv[i + 1];
if (!args.host || !args.engine) {
  console.log('usage: node testing/element_resize_native.mjs --host <apiclient-host> --engine <qjs.cwasm> [--log <file>]');
  process.exit(2);
}

// Each row: what it is, its markup, the press (from the border box's right and bottom, or its left where negative), the
// drag, and Chrome's answer: offsetWidth, offsetHeight, the style attribute, and whether the box took the focus.
const ROWS = [
  ['a textarea', '<textarea>ab</textarea>', 5, 5, 40, 30, [146, 86, 'width: 140px; height: 80px;', false]],
  ['a textarea made smaller', '<textarea>ab</textarea>', 5, 5, -40, -20, [66, 36, 'width: 60px; height: 30px;', false]],
  ['a textarea made no smaller than its corner', '<textarea>ab</textarea>', 5, 5, -300, -20, [15, 36, 'width: 9px; height: 30px;', false]],
  ['resize: horizontal', '<textarea style="resize:horizontal">ab</textarea>', 5, 5, 40, 30, [146, 56, 'resize: horizontal; width: 140px;', false]],
  ['resize: vertical', '<textarea style="resize:vertical">ab</textarea>', 5, 5, 40, 30, [106, 86, 'resize: vertical; height: 80px;', false]],
  ['resize: none', '<textarea style="resize:none">ab</textarea>', 5, 5, 40, 30, [106, 56, 'resize:none', true]],
  ['box-sizing: border-box', '<textarea style="box-sizing:border-box;padding:5px">ab</textarea>', 8, 8, 40, 30,
   [140, 80, 'box-sizing: border-box; padding: 5px; width: 140px; height: 80px;', false]],
  ['a largest width', '<textarea style="max-width:130px">ab</textarea>', 5, 5, 60, 30, [136, 86, 'max-width: 130px; width: 160px; height: 80px;', false]],
  ['a smallest height', '<textarea style="min-height:40px">ab</textarea>', 5, 5, 10, -30, [116, 46, 'min-height: 40px; width: 110px; height: 20px;', false]],
  ['an auto scroller', '<div style="overflow:auto;resize:both">ab</div>', 5, 5, 40, 30, [146, 86, 'overflow: auto; resize: both; width: 140px; height: 80px;', false]],
  ['a hidden scroller', '<div style="overflow:hidden;resize:both">ab</div>', 5, 5, 40, 30, [146, 86, 'overflow: hidden; resize: both; width: 140px; height: 80px;', false]],
  ['no scroller', '<div style="resize:both">ab</div>', 5, 5, 40, 30, [106, 56, 'resize:both', false]],
  ['right to left', '<div dir=rtl style="overflow:auto;resize:both">ab</div>', -5, 5, 40, 30, [66, 86, 'overflow: auto; resize: both; width: 60px; height: 80px;', false]],
  ['a press that is prevented', '<textarea onmousedown="event.preventDefault()">ab</textarea>', 5, 5, 40, 30, [106, 56, '', false]],
  ['a press beside the corner', '<textarea>ab</textarea>', 25, 5, 40, 30, [106, 56, '', true]],
  ['a disabled textarea', '<textarea disabled>ab</textarea>', 5, 5, 40, 30, [146, 86, 'width: 140px; height: 80px;', false]],
  ['resize: inline', '<textarea style="resize:inline">ab</textarea>', 5, 5, 40, 30, [146, 56, 'resize: inline; width: 140px;', false]],
  ['a percentage width', '<div style="overflow:auto;resize:both;width:50%">ab</div>', 5, 5, 40, 30, [146, 86, 'overflow: auto; resize: both; width: 140px; height: 80px;', false]],
];
const TOP = 75;   // the height of the window's own bars
const place = (i) => [(i % 3) * 300 + 100, Math.floor(i / 3) * 110 + 5];
const PAGE = `<!doctype html><title>resize</title><style>body{margin:0;font:16px/20px sans-serif}
.c{position:absolute;width:200px;height:90px}.c>*{width:100px;height:50px;margin:0;box-sizing:content-box;border:1px solid gray;padding:2px;font:inherit;display:block}
#end{position:absolute;left:950px;top:0;width:50px;height:50px;background:silver}</style>
${ROWS.map(([, html], i) => `<div class=c style="left:${place(i)[0]}px;top:${place(i)[1]}px">${html}</div>`).join('\n')}
<div id=end></div>
<script>
const all = [...document.querySelectorAll('.c')].map((c) => c.firstElementChild), focused = new Set;
addEventListener('focus', (e) => focused.add(e.target), true);
document.getElementById('end').onmouseenter = () => fetch('/result', { method: 'POST',
  body: JSON.stringify(all.map((el) => [el.offsetWidth, el.offsetHeight, el.getAttribute('style') || '', focused.has(el)])) });
</script>`;

let got = null;
const server = createServer((req, res) => {
  if (req.url === '/result') {
    let body = '';
    req.on('data', (d) => { body += d; });
    req.on('end', () => { got = JSON.parse(body); res.end(); });
    return;
  }
  res.writeHead(req.url === '/' ? 200 : 404, { 'Content-Type': 'text/html' });
  res.end(req.url === '/' ? PAGE : '');
});
await new Promise((r) => server.listen(0, '127.0.0.1', r));
const dir = mkdtempSync(join(tmpdir(), 'element-resize-'));
const net = join(dirname(args.host), 'apiclient-net-process' + (process.platform === 'win32' ? '.exe' : ''));
const host = spawn(args.host, ['--engine', args.engine, '--net-process', net, '--user-data-dir', join(dir, 'profile'),
                               '--scripted-window', '-', '--seed', `http://127.0.0.1:${server.address().port}/`],
                   { stdio: ['pipe', 'ignore', 'pipe'], env: { ...process.env, NO_PROXY: '127.0.0.1', no_proxy: '127.0.0.1' } });
let err = '', gone = null;
host.stderr.on('data', (d) => { err += d; });
const ended = new Promise((r) => host.on('close', (c, sig) => r(gone = sig || String(c))));
const settles = async (met) => {
  for (const end = Date.now() + 60000; !met() && gone === null && Date.now() < end;) await new Promise((r) => setTimeout(r, 50));
  return met();
};
host.stdin.write('resize 1100 900\n');
await settles(() => /^\[host\] @SHOWN .*\n/m.test(err));
for (const [i, [, html, right, bottom, dx, dy]] of ROWS.entries()) {
  const [left, top] = place(i), edges = html.includes('border-box') ? 0 : 6;
  const x = right > 0 ? left + 100 + edges - right : left - right, y = top + 50 + edges - bottom + TOP;
  host.stdin.write(`move ${x} ${y}\npress\nmove ${x + dx / 2} ${y + dy / 2}\nmove ${x + dx} ${y + dy}\nrelease\n`);
}
host.stdin.write(`move 940 ${TOP + 20}\nmove 970 ${TOP + 20}\n`);
await settles(() => got !== null);
if (gone === null) host.stdin.write('close\n');
const stop = setTimeout(() => host.kill('SIGKILL'), 60000);
const code = await ended;
clearTimeout(stop);
server.close();
if (args.log) writeFileSync(args.log, err);
rmSync(dir, { recursive: true, force: true });
const rows = ROWS.map(([what, , , , , , want], i) => [what, JSON.stringify(got?.[i]) === JSON.stringify(want), JSON.stringify(got?.[i])]);
rows.push(['the session ends with status 0', code === '0', `status ${code}`]);
for (const [what, ok, detail] of rows) console.log(`  ${ok ? 'PASS' : 'FAIL'} ${what} (${detail})`);
process.exit(rows.every((r) => r[1]) ? 0 : 1);
