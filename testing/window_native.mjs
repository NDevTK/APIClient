// What a person does in the window, with no screen: apiclient-host --scripted-window types an address, goes back and reloads, opens a
// request that the solver found and sends it, takes the panel's edge, closes the panel and opens it, resizes the window, scrolls a
// page and closes it; then a second session stands on the same profile. The rows compare what the server was asked with what the acts
// lead to, and what the window shows of the page with the page's colours.
// `--pictures <dir>` keeps what the window showed, as PPM files.
//
//   node testing/window_native.mjs --host <apiclient-host> [--pictures <dir>] [--log <file>]
"use strict";
import { spawn } from 'node:child_process';
import { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { crc32, deflateSync } from 'node:zlib';
import { hostArguments, report } from './host_session.mjs';

const args = hostArguments('window_native.mjs', ['host'], ' [--pictures <dir>] [--log <file>]');
const FIRST = `<!doctype html><title>first</title><script>
if (new URLSearchParams(location.search).get('admin') === 'yes') fetch('/hidden?by=1');
document.write('<p>' + decodeURIComponent(location.hash.slice(1)) + '</p>');
</script>`;
// An image of one pixel, a PNG, that the server has, and another one that stands in the page itself.
const chunk = (type, data) => { const body = Buffer.concat([Buffer.from(type), data]), ends = Buffer.alloc(8);
  ends.writeUInt32BE(data.length); ends.writeUInt32BE(crc32(body), 4); return Buffer.concat([ends.subarray(0, 4), body, ends.subarray(4)]); };
const png = (color) => Buffer.concat([Buffer.from('\x89PNG\r\n\x1a\n', 'latin1'), chunk('IHDR', Buffer.from([0, 0, 0, 1, 0, 0, 0, 1, 8, 2, 0, 0, 0])),
  chunk('IDAT', deflateSync(Buffer.concat([Buffer.of(0), Buffer.from(color, 'hex')]))), chunk('IEND', Buffer.alloc(0))]);
const IMAGES = ['102030', '405060'], image = (src, left) => `<img src="${src}" style="display:block;width:50px;height:50px;margin-left:${left}px">`;
const PICTURES = image('/pixel.png', 200) + image(`data:image/png;base64,${png(IMAGES[1]).toString('base64')}`, 200);
// Bands of 400 pixels, each of one colour, on a page whose solver has paths to go on with.
const BANDS = ['c80000', '00c800', '0000c8', 'c8c800'];
const TALL = `<!doctype html><title>tall</title><body style="margin:0">${BANDS.map((c, i) => `<div style="height:400px;background:#${c}">${i ? '' : PICTURES}</div>`).join('')}
<script>let n = 0; for (const k of 'abcdefghijklmnop') if (new URLSearchParams(location.search).get(k)) n++; document.title += n;</script>`;
// The first band is a link to the third.
const PARTS = `<!doctype html><title>parts</title><body style="margin:0">${BANDS.map((c, i) => `<a id="b${i}" href="#b2" style="display:block;height:400px;background:#${c}"></a>`).join('')}<div style="height:900px"></div>`;
// Green and red halves of the window, which one that is narrow has blue, and each new width is told.
const SIZED = `<!doctype html><title>sized</title><style>body { margin: 0 } div { width: 50%; height: 400px; background: #00c800; border-right: 50vw solid #c80000 }
@media (max-width: 800px) { div { background: #0000c8 } }</style><body><div></div><script>
addEventListener('resize', () => fetch('/width?' + innerWidth + matchMedia('(max-width: 800px)').matches));</script>`;
const asked = [];
const server = createServer((req, res) => {
  if (req.url === '/favicon.ico') { res.writeHead(404); return res.end(); }
  asked.push({ what: `${req.method} ${req.url}`, cache: req.headers['cache-control'] ?? '' });
  if (req.url === '/pixel.png') { res.writeHead(200, { 'Content-Type': 'image/png' }); return res.end(png(IMAGES[0])); }
  const page = { '/': FIRST, '/second': '<!doctype html><title>second</title><p>second', '/tall': TALL, '/parts': PARTS, '/sized': SIZED }[req.url];
  res.writeHead(200, { 'Content-Type': page ? 'text/html' : 'application/json' });
  res.end(page ?? '{"hidden":true}');
});
await new Promise((r) => server.listen(0, '127.0.0.1', r));
const port = server.address().port;

const dir = mkdtempSync(join(tmpdir(), 'window-'));
// A cell of the window's text is 12 pixels wide and 22 high (host/src/screen.rs).
const click = (column, line) => [`move ${column * 12 + 6} ${line * 22 + 11}`, 'press', 'release'];
const type = (text) => [...text].map((c) => `key ${c} Unidentified 0 ${c}`);
const picture = (name) => (args.pictures ? [`picture ${join(resolve(args.pictures), name + '.ppm')}`] : []);
const seen = (name) => [`picture ${join(dir, name + '.ppm')}`, ...picture(name)];
// The colour of a picture's pixel, as BANDS has them.
function pixel(name, x, y) {
  const file = join(dir, name + '.ppm');
  if (!existsSync(file)) return 'no picture';
  const bytes = readFileSync(file), [head, width] = /^P6\s(\d+)\s\d+\s255\s/.exec(bytes.subarray(0, 40).toString('latin1'));
  const at = head.length + 3 * (y * Number(width) + x);
  return bytes.subarray(at, at + 3).toString('hex');
}
// The window opens this wide, and the panel in it 840 pixels. The toolbar is the second line, and the panel's first the one below.
const WIDTH = 1400;
const PANEL = Math.floor((WIDTH - 840) / 12) + 1, API = [PANEL + 15, 2], ADDRESS = [40, 1], BACK = [2, 1], RELOAD = [10, 1], SEND = [PANEL + 3, 4];
const FIND = [
  'wait 6000', ...picture('findings'), ...click(...API), 'wait 500', ...picture('requests'),
];
const ACTS = [
  ...FIND, ...click(...ADDRESS), ...type(`127.0.0.1:${port}/second`), 'key Enter Enter 13', 'wait 2000', ...picture('second'),
  ...click(...BACK), 'wait 2000', ...click(...RELOAD), 'wait 4000',
  // The first row of the list is its heading, the second the request; its detail offers to send it, and the form does.
  'key ArrowDown ArrowDown 40', 'key ArrowDown ArrowDown 40', 'key Enter Enter 13', 'wait 500', ...picture('detail'),
  ...click(...SEND), 'wait 500', ...picture('form'), ...click(...SEND), 'wait 1500', ...picture('sent'),
  // The panel's edge is taken to the left, F12 closes the panel and opens it again.
  `move ${PANEL * 12 - 2} 400`, 'press', 'move 400 400', 'release', 'wait 500', ...picture('wide'),
  'key F12 F12 123', 'wait 500', ...picture('closed'), 'key F12 F12 123', 'resize 700 500', 'wait 500', ...picture('small'),
  'resize 1400 900', ...click(...ADDRESS), ...type(`127.0.0.1:${port}/tall`), 'key Enter Enter 13', 'wait 4000', ...seen('top'),
  'move 100 300', 'wheel 0 500', 'wait 1000', ...seen('down'), 'wheel 0 9000', 'wait 1000', ...seen('end'),
  // Back within a page is no load.
  ...click(...ADDRESS), ...type(`127.0.0.1:${port}/parts`), 'key Enter Enter 13', 'wait 2000', 'move 100 300', 'press', 'release', 'wait 1000', ...seen('part'),
  ...click(...BACK), 'wait 1000', ...seen('back'),
  ...click(...ADDRESS), ...type(`127.0.0.1:${port}/sized`), 'key Enter Enter 13', 'wait 3000', ...seen('narrow'),
  'key F12 F12 123', 'wait 2000', ...seen('whole'), 'resize 1000 700', 'wait 2000', 'close',
];

async function session(acts) {
  asked.length = 0;
  const script = join(dir, 'script');
  writeFileSync(script, acts.join('\n') + '\n');
  const env = Object.fromEntries(Object.entries(process.env).filter(([k]) => !/^https?_proxy$/i.test(k)));
  const host = spawn(args.host, ['--user-data-dir', join(dir, 'profile'), '--host-resolver-rules', 'MAP * 127.0.0.1',
                                 '--scripted-window', script, '--seed', `http://127.0.0.1:${port}/`],
                     { stdio: ['ignore', 'pipe', 'pipe'], env });
  let text = '';
  host.stdout.on('data', (d) => { text += d; });
  host.stderr.on('data', (d) => { text += d; });
  // A backstop: a session that has not ended by then is stopped, and its status says so.
  const stop = setTimeout(() => host.kill('SIGKILL'), 120000);
  const code = await new Promise((r) => host.on('close', (c, signal) => r(signal ?? c)));
  clearTimeout(stop);
  return { code, text, asked: asked.map((r) => r.what), caches: asked.map((r) => r.cache) };
}

const first = await session(ACTS), second = await session([...FIND, 'close']);
server.close();
if (args.log) writeFileSync(args.log, `== session 1\n${first.text}\n== session 2\n${second.text}`);
const bands = ['top', 'down', 'end'].map((name) => pixel(name, 100, 300)).join(', ');
const parts = ['part', 'back'].map((name) => pixel(name, 100, 300)).join(', ');
const sized = [pixel('narrow', 100, 300), pixel('whole', 600, 300), pixel('whole', 1300, 300)].join(', ');
const images = [25, 75].map((y) => pixel('top', 225, 44 + y)).join(', ');
const kept = readFileSync(join(dir, 'profile', 'Default', 'Panel Width'), 'utf8').trim().split('\n').pop();
rmSync(dir, { recursive: true, force: true });
const visits = first.asked.filter((r) => !r.startsWith('GET /width'));
const widths = first.asked.filter((r) => r.startsWith('GET /width')).map((r) => r.slice(11));
report([
  ['the first session ends with status 0', first.code === 0, `status ${first.code}`],
  ['the server was asked what the acts lead to', JSON.stringify(visits) === JSON.stringify(['GET /', 'GET /second', 'GET /', 'GET /', 'GET /hidden?by=1', 'GET /tall', 'GET /pixel.png', 'GET /parts', 'GET /sized']), visits.join(', ')],
  ['the reload alone asks past the cache', JSON.stringify(first.caches.slice(0, 4)) === JSON.stringify(['', '', '', 'max-age=0']), JSON.stringify(first.caches)],
  ['the window shows the page, and the wheel scrolls it to its end', bands === [BANDS[0], BANDS[1], BANDS[2]].join(', '), bands],
  ['a link goes to a part of the page, and Back to where it was', parts === [BANDS[2], BANDS[0]].join(', '), parts],
  ['the page has the window that the closed panel leaves it', sized === '0000c8, 00c800, c80000', sized],
  ['the page hears of each new width', JSON.stringify(widths) === JSON.stringify(['1400false', '1000false']), widths.join(', ')],
  ['the images of the page are drawn, that of the server and its own', images === IMAGES.join(', '), images],
  ['the profile keeps the width that the person gave the panel', kept === String(WIDTH - 400), kept],
  ['the solver found the attack on the page', /@FOUND /.test(first.text), ''],
  ['the second session on the profile ends with status 0', second.code === 0 && second.asked.length === 1, `status ${second.code}; ${second.asked.join(', ')}`],
]);
