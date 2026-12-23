// The pointer over a page: apiclient-host --scripted-window moves it over the boxes of a loopback page, and the cursor the
// window would show there is compared with what Chrome 159.0.8154.112 shows at the same place (read from the X server).
//
//   node testing/page_cursor_native.mjs --host <apiclient-host> --engine <qjs.cwasm> [--log <file>]
"use strict";
import { spawn } from 'node:child_process';
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { deflateSync } from 'node:zlib';

const args = {};
for (let i = 2; i < process.argv.length; i += 2) args[process.argv[i].replace(/^--/, '')] = process.argv[i + 1];
if (!args.host || !args.engine) {
  console.log('usage: node testing/page_cursor_native.mjs --host <apiclient-host> --engine <qjs.cwasm> [--log <file>]');
  process.exit(2);
}

// A one colour PNG, `n` pixels a side.
const png = (n) => {
  const table = Array.from({ length: 256 }, (_, c) => { for (let k = 0; k < 8; k++) c = c & 1 ? 0xEDB88320 ^ (c >>> 1) : c >>> 1; return c >>> 0; });
  const crc = (b) => { let c = 0xFFFFFFFF; for (const x of b) c = table[(c ^ x) & 255] ^ (c >>> 8); return (c ^ 0xFFFFFFFF) >>> 0; };
  const u32 = (v) => { const b = Buffer.alloc(4); b.writeUInt32BE(v); return b; };
  const chunk = (type, data) => { const b = Buffer.concat([Buffer.from(type), data]); return Buffer.concat([u32(data.length), b, u32(crc(b))]); };
  const row = Buffer.concat([Buffer.from([0]), Buffer.alloc(n * 3, 200)]);
  return Buffer.concat([Buffer.from('\x89PNG\r\n\x1a\n', 'latin1'), chunk('IHDR', Buffer.concat([u32(n), u32(n), Buffer.from([8, 2, 0, 0, 0])])),
                        chunk('IDAT', deflateSync(Buffer.concat(Array(n).fill(row)))), chunk('IEND', Buffer.alloc(0))]);
};

// Each row: its style, its content, where in it the pointer goes, and Chrome's cursor there. Two rows in a line that agree
// would say one thing once, so an arrow lies between them.
const ROWS = [
  ['the text of a paragraph', '', 'short text', 10, 'text'],
  ['the line past the text', '', 'short text', 250, 'default'],
  ['a link', '', '<a href=x>a link</a>', 10, 'pointer'],
  ['text that is not selected', 'user-select:none', 'no select', 10, 'default'],
  ['what is edited, past its text', '', '<div contenteditable>edit</div>', 200, 'text'],
  ['a label', '', '<label>label</label>', 10, 'default'],
  ['an image', 'cursor:url(24.png),move', '', 10, 'image 24x24 at 0,0'],
  ['an image with its hot spot', 'cursor:url(24.png) 5 7,move', '', 10, 'image 24x24 at 5,7'],
  ['the second image where the first is missing', 'cursor:url(none.png),url(24.png) 1 1,move', '', 10, 'image 24x24 at 1,1'],
  ['the keyword where the image is missing', 'cursor:url(none.png),move', '', 10, 'move'],
  ['the keyword where the image is too large', 'cursor:url(140.png),help', '', 10, 'help'],
  ['no cursor', 'cursor:none', '', 10, 'hidden'],
  ['a button', '', '<button>button</button>', 10, 'default'],
  ['a text field', '', '<input value=ab size=5>', 10, 'text'],
  ['a hot spot outside the image', 'cursor:url(24.png) 90 7,help', '', 10, 'image 24x24 at 23,7'],
  ['a link whose cursor is auto', '', '<a href=x style="cursor:auto">auto link</a>', 10, 'text'],
  ['a keyword on the parent', 'cursor:grab', '<div>parent</div>', 10, 'grab'],
  ['a script that changes it', 'cursor:wait" onmousemove="this.style.cursor=\'crosshair\'', '', 10, 'crosshair'],
];
const TOP = 75, STEP = 40;   // the height of the window's own bars, and of a row
const PAGE = `<!doctype html><title>cursor</title><style>body{margin:0;font:20px/30px sans-serif}
body>div{position:absolute;left:20px;width:300px;height:30px}button,input{font:inherit;height:30px;margin:0;padding:0 5px;border:0}</style>
${ROWS.map(([, style, html], i) => `<div style="top:${i * STEP + 5}px;${style}">${html}</div>`).join('\n')}`;

const server = createServer((req, res) => {
  const image = /^\/(24|140)\.png$/.exec(req.url);
  if (image) { res.writeHead(200, { 'Content-Type': 'image/png' }); return res.end(png(Number(image[1]))); }
  res.writeHead(req.url === '/' ? 200 : 404, { 'Content-Type': 'text/html' });
  res.end(req.url === '/' ? PAGE : '');
});
await new Promise((r) => server.listen(0, '127.0.0.1', r));
const own = `http://127.0.0.1:${server.address().port}/`;
const dir = mkdtempSync(join(tmpdir(), 'page-cursor-'));
const net = join(dirname(args.host), 'apiclient-net-process' + (process.platform === 'win32' ? '.exe' : ''));
const host = spawn(args.host, ['--engine', args.engine, '--net-process', net, '--user-data-dir', join(dir, 'profile'),
                               '--scripted-window', '-', '--seed', own],
                   { stdio: ['pipe', 'ignore', 'pipe'], env: { ...process.env, NO_PROXY: '127.0.0.1', no_proxy: '127.0.0.1' } });
let err = '', gone = null;
host.stderr.on('data', (d) => { err += d; });
const ended = new Promise((r) => host.on('close', (c, sig) => r(gone = sig || String(c))));
const now = () => [...err.matchAll(/^\[window\] @CURSOR (.*)\n/gm)].at(-1)?.[1] ?? 'default';
const settles = async (met) => {
  for (const end = Date.now() + 20000; !met() && gone === null && Date.now() < end;) await new Promise((r) => setTimeout(r, 50));
  return met();
};
await settles(() => /^\[host\] @SHOWN .*\n/m.test(err));
const rows = [];
for (const [i, [what, , , x, want]] of ROWS.entries()) {
  // From a place of the other kind, so that a cursor left from the row before answers for none.
  const from = want === 'default' ? [60, 20 + TOP] : [700, 20 + TOP];
  host.stdin.write(`move ${from[0]} ${from[1]}\n`);
  await settles(() => now() === (want === 'default' ? 'text' : 'default'));
  host.stdin.write(`move ${20 + x} ${i * STEP + 20 + TOP}\nmove ${21 + x} ${i * STEP + 20 + TOP}\n`);
  const ok = await settles(() => now() === want);
  rows.push([`${what}: ${want}`, ok, now()]);
}
if (gone === null) host.stdin.write('close\n');
const stop = setTimeout(() => host.kill('SIGKILL'), 60000);
const code = await ended;
clearTimeout(stop);
server.close();
if (args.log) writeFileSync(args.log, err);
rmSync(dir, { recursive: true, force: true });
rows.push(['the session ends with status 0', code === '0', `status ${code}`]);
for (const [what, ok, detail] of rows) console.log(`  ${ok ? 'PASS' : 'FAIL'} ${what} (${detail})`);
process.exit(rows.every((r) => r[1]) ? 0 : 1);
