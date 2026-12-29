// What a person copies in the window reaches other programs, and what they copy there comes with a paste: the system's clipboard beside the
// system's own tool for it (`Get-Clipboard` and `Set-Clipboard`, `pbpaste` and `pbcopy`, `xclip` on X11).
//
//   node testing/window_clipboard_native.mjs --host <apiclient-host>
"use strict";
import { execFileSync, spawn } from 'node:child_process';
import { mkdtempSync, rmSync } from 'node:fs';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { crc32, deflateSync, inflateSync } from 'node:zlib';
import { hostArguments, killsLate, notRun } from './host_session.mjs';
import { TOP, command, type } from './window_places.mjs';

const args = hostArguments('window_clipboard_native.mjs', ['host']);
if (process.platform === 'linux' && !process.env.DISPLAY) notRun('no X server is named by DISPLAY, whose clipboard it is about');
const shell = (does) => ['powershell', '-NoProfile', '-Command', `[Console]::InputEncoding = [Console]::OutputEncoding = New-Object Text.UTF8Encoding $false; ${does}`];
const TOOL = {
  win32: { gets: shell('[Console]::Out.Write((Get-Clipboard -Raw))'), puts: shell('Set-Clipboard -Value ([Console]::In.ReadToEnd())') },
  darwin: { gets: ['pbpaste'], puts: ['pbcopy'] },
  linux: { gets: ['xclip', '-selection', 'clipboard', '-out'], puts: ['xclip', '-selection', 'clipboard', '-in'] },
}[process.platform];
// Markup as each system has it, in ASCII: of the tools of Windows not every one reads UTF-8 there.
const forms = "Add-Type -AssemblyName System.Windows.Forms; [Windows.Forms.Clipboard]";
const MARKUP = {
  win32: {
    gets: () => run(shell(`${forms}::GetText('Html')`)),
    puts: (html) => {
      const lines = (at) => `Version:0.9\r\nStartHTML:${at[0]}\r\nEndHTML:${at[1]}\r\nStartFragment:${at[2]}\r\nEndFragment:${at[3]}\r\n`.replace(/\d{3,}/g, (n) => n.padStart(8, '0'));
      const [head, tail] = ['<html><body>around<!--StartFragment-->', '<!--EndFragment-->around</body></html>'], start = lines([1000, 1000, 1000, 1000]).length;
      const from = start + head.length, to = from + html.length, pad = (n) => String(n).padStart(8, '0');
      run(shell(`${forms}::SetText([Console]::In.ReadToEnd(), 'Html')`), lines([start, to + tail.length, from, to].map(pad)) + head + html + tail);
    },
  },
  darwin: {
    gets: () => Buffer.from(/HTML([0-9A-F]*)/.exec(run(['osascript', '-e', 'the clipboard as \u00ABclass HTML\u00BB']))?.[1] ?? '', 'hex').toString(),
    puts: (html) => run(['osascript', '-'], `set the clipboard to {\u00ABclass HTML\u00BB:\u00ABdata HTML${Buffer.from(html).toString('hex')}\u00BB}`),
  },
  linux: {
    gets: () => run(['xclip', '-selection', 'clipboard', '-target', 'text/html', '-out']),
    puts: (html) => execFileSync('xclip', ['-selection', 'clipboard', '-target', 'text/html', '-in'], { input: html, stdio: ['pipe', 'ignore', 'ignore'] }),
  },
}[process.platform];
// A picture as each system has it, by its file in base64 where a tool speaks text. `bitmap`: its first pixel as a program sees it that asks for no file.
const PICTURE = {
  win32: {
    gets: () => Buffer.from(run(shell(`${forms}::GetData('PNG') | % { [Console]::Out.Write([Convert]::ToBase64String($_.ToArray())) }`)), 'base64'),
    puts: (file) => run(shell(`${forms}::SetImage([Drawing.Image]::FromStream([IO.MemoryStream]::new([Convert]::FromBase64String([Console]::In.ReadToEnd()))))`), file.toString('base64')),
    bitmap: () => run(shell(`${forms}::GetImage() | % { $of = $_.GetPixel(0, 0); [Console]::Out.Write("$($_.Width)x$($_.Height) $($of.R) $($of.G) $($of.B)") }`)),
  },
  darwin: {
    gets: () => Buffer.from(/PNGf([0-9A-F]*)/.exec(run(['osascript', '-e', 'the clipboard as \u00ABclass PNGf\u00BB']))?.[1] ?? '', 'hex'),
    puts: (file) => run(['osascript', '-'], `set the clipboard to {\u00ABclass PNGf\u00BB:\u00ABdata PNGf${file.toString('hex')}\u00BB}`),
  },
  linux: {
    gets: () => { try { return execFileSync('xclip', ['-selection', 'clipboard', '-target', 'image/png', '-out'], { env, maxBuffer: 1 << 27, stdio: ['ignore', 'pipe', 'ignore'] }); } catch { return Buffer.alloc(0); } },
    puts: (file) => execFileSync('xclip', ['-selection', 'clipboard', '-target', 'image/png', '-in'], { input: file, stdio: ['pipe', 'ignore', 'ignore'] }),
  },
}[process.platform];
const env = { ...process.env, LC_CTYPE: 'UTF-8' };
// The tool of X11 stays behind its answer to serve what it has, so none of its output is waited for.
const gets = () => execFileSync(TOOL.gets[0], TOOL.gets.slice(1), { encoding: 'utf8', env }).replaceAll('\r\n', '\n');
const run = ([tool, ...given], input) => { try { return execFileSync(tool, given, { encoding: 'utf8', env, input, maxBuffer: 1 << 27 }); } catch (why) { return `${why}`; } };
const puts = (text) => execFileSync(TOOL.puts[0], TOOL.puts.slice(1), { input: text, stdio: ['pipe', 'ignore', 'ignore'], env });

const OWN = 'one “two”\nthrée 漢字 🙂', OTHER = 'of another\nprögram 漢 🙂';
// The file of rows of red, green and blue, and those of one whose rows say what they are more than the one above, as this browser writes them.
const chunk = (kind, data) => { const all = Buffer.concat([Buffer.from(kind), data]), size = Buffer.alloc(4), sum = Buffer.alloc(4); size.writeUInt32BE(data.length); sum.writeUInt32BE(crc32(all)); return Buffer.concat([size, all, sum]); };
const png = (width, height, pixels) => {
  const head = Buffer.alloc(13), rows = [];
  head.writeUInt32BE(width); head.writeUInt32BE(height, 4); head[8] = 8; head[9] = 2;
  for (let y = 0; y < height; y += 1) rows.push(Buffer.from([0]), pixels.subarray(y * width * 3, (y + 1) * width * 3));
  return Buffer.concat([Buffer.from('\x89PNG\r\n\x1a\n', 'latin1'), chunk('IHDR', head), chunk('IDAT', deflateSync(Buffer.concat(rows))), chunk('IEND', Buffer.alloc(0))]);
};
const pixels = (file) => {
  if (file.length < 33 || file.toString('latin1', 1, 4) !== 'PNG') return `no picture of ${file.length} bytes`;
  const [width, height] = [file.readUInt32BE(16), file.readUInt32BE(20)], parts = [], size = width * (file[25] === 2 ? 3 : 4);
  for (let at = 8; at < file.length; at += 12 + file.readUInt32BE(at)) if (file.toString('latin1', at + 4, at + 8) === 'IDAT') parts.push(file.subarray(at + 8, at + 8 + file.readUInt32BE(at)));
  const data = inflateSync(Buffer.concat(parts)), own = Buffer.alloc(size * height);
  for (let y = 0; y < height; y += 1) {
    if (data[y * (size + 1)] !== 2) return `a filter ${data[y * (size + 1)]}`;
    for (let x = 0; x < size; x += 1) own[y * size + x] = data[y * (size + 1) + 1 + x] + (y && own[(y - 1) * size + x]);
  }
  return said(width, height, own);
};
const said = (width, height, own) => `${width}x${height} ${own.length < 40 ? [...own].join(' ') : crc32(own)}`;
const SMALL = Buffer.from([255, 0, 0, 0, 255, 0, 0, 0, 255, 1, 2, 3, 250, 251, 252, 9, 8, 7]);
const LARGE = Buffer.alloc(350 * 300 * 3);
for (let at = 0, n = 1; at < LARGE.length; at += 1) { n = (Math.imul(n, 1103515245) + 12345) >>> 0; LARGE[at] = n >>> 24; }

let told = [];
const server = createServer((req, res) => {
  let body = '';
  req.on('data', (of) => { body += of; }).on('end', () => {
    if (req.url === '/told') { told.push(body); return res.end(); }
    if (req.url === '/small.png') { res.writeHead(200, { 'Content-Type': 'image/png' }); return res.end(png(3, 2, SMALL)); }
    res.writeHead(200, { 'Content-Type': 'text/html; charset=utf-8', 'Cache-Control': 'no-store' });
    return res.end(`<!doctype html><style>body { margin: 0 } textarea { position: absolute; left: 20px; top: 20px; width: 300px; height: 100px } #e { position: absolute; left: 20px; top: 150px; width: 300px; height: 100px } #p { position: absolute; left: 20px; top: 300px; width: 100px; height: 100px } #i { position: absolute; left: 200px; top: 300px; width: 90px; height: 60px }</style><textarea id=t>${OWN}</textarea><div id=e contenteditable>a<b class=c>b</b></div><button id=p>p</button><img id=i src=/small.png alt="a &lt;b>"><div id=d tabindex=0 style="position: absolute; left: 320px; top: 300px; width: 60px; height: 60px">d</div>
<script>const tell = (what) => fetch('/told', { method: 'POST', body: what }); t.onfocus = () => tell('focus'); t.oncopy = () => tell('copy'); t.oninput = () => tell('has ' + t.value); e.onfocus = () => tell('focus of e'); e.oncopy = () => tell('copy of e');
e.oninput = () => tell('holds ' + e.innerHTML); 
const pixels = async (of) => {
  const bitmap = await createImageBitmap(of), canvas = Object.assign(document.createElement('canvas'), { width: bitmap.width, height: bitmap.height }), context = canvas.getContext('2d');
  context.drawImage(bitmap, 0, 0);
  return bitmap.width + 'x' + bitmap.height + ' ' + [...context.getImageData(0, 0, bitmap.width, bitmap.height).data].filter((v, at) => at % 4 < 3).join(' ');
};
p.onclick = async () => {
  const canvas = Object.assign(document.createElement('canvas'), { width: 350, height: 300 }), context = canvas.getContext('2d'), own = context.createImageData(350, 300);
  for (let at = 0, n = 1; at < own.data.length; at += 1) { if (at % 4 === 3) { own.data[at] = 255; continue; } n = (Math.imul(n, 1103515245) + 12345) >>> 0; own.data[at] = n >>> 24; }
  context.putImageData(own, 0, 0);
  try { await navigator.clipboard.write([new ClipboardItem({ 'image/png': new Promise((done) => canvas.toBlob(done)) })]); tell('wrote'); } catch (e) { tell('wrote ' + e); }
};
d.onfocus = () => tell('focus of d');
d.oncopy = (of) => { of.clipboardData.setData('a/b', 'x'); of.preventDefault(); tell('copy of d'); };
d.onpaste = (of) => tell('d gets ' + JSON.stringify(of.clipboardData.types.map((type) => [type, of.clipboardData.getData(type)])));
e.onpaste = async (of) => { const file = of.clipboardData.files[0]; if (file) tell('pasted ' + [file.name, file.type, of.clipboardData.types, await pixels(file)].join(';')); };
i.complete ? tell('ready') : i.onload = () => tell('ready');</script>`);
  });
});
await new Promise((r) => server.listen(0, '127.0.0.1', r));
const nap = (ms) => new Promise((r) => setTimeout(r, ms));
const until = async (is, ms = 15000) => { for (const end = Date.now() + ms; !is() && Date.now() < end;) await nap(100); return is(); };

const profile = mkdtempSync(join(tmpdir(), 'clipboard-'));
const plain = Object.fromEntries(Object.entries(process.env).filter(([k]) => !/^https?_proxy$/i.test(k)));
const host = spawn(args.host, ['--user-data-dir', profile, '--host-resolver-rules', 'MAP * 127.0.0.1', '--disable-solver', '--scripted-window', '-', '--window-size=900,700',
  '--seed', `http://127.0.0.1:${server.address().port}/page`], { env: plain, stdio: ['pipe', 'ignore', 'pipe'] });
let text = '';
host.stderr.on('data', (d) => { text += d; });
const ended = new Promise((r) => host.on('close', r));
const put = (...lines) => lines.forEach((line) => host.stdin.write(`${line}\n`));
const letter = (of) => command(`key ${of} Key${of.toUpperCase()} ${of.toUpperCase().charCodeAt(0)}`);

const rows = [];
const row = (name, holds, said = '') => { rows.push(holds); console.log(`  ${holds ? 'PASS' : 'FAIL'} ${name}${holds ? '' : ` (${said})`}`); };
row('the page runs', await until(() => told.includes('ready'), 30000), text.slice(-600));
puts('before');
row('the tool has what it put there', gets() === 'before', JSON.stringify(gets()));
put('clipboard', 'drawn', `move 60 ${60 + TOP}`, 'press', 'release');
await until(() => told.includes('focus'));
put(...letter('a'), ...letter('c'));
await until(() => told.includes('copy'));
let found = '';
await until(() => { found = gets(); return found === OWN; });
row('another program has what is copied here', found === OWN, `${JSON.stringify(found)}; ${/@COPYREFUSED[^\n]*/.exec(text)?.[0] ?? ''}`);
puts(OTHER);
// xclip is through before the server knows that it has the clipboard.
await until(() => gets() === OTHER);
put(...letter('v'));
await until(() => told.includes(`has ${OTHER}`));
row('what another program copied is pasted here', told.includes(`has ${OTHER}`), JSON.stringify(told.slice(-3)));
put(`move 60 ${190 + TOP}`, 'press', 'release');
await until(() => told.includes('focus of e'));
put(...letter('a'), ...letter('c'));
await until(() => told.includes('copy of e'));
await until(() => { found = MARKUP.gets(); return /<b class="c"/.test(found); });
row('another program has the markup of what is copied here', /a(<\/span>)?<b class="c"[^>]*>b<\/b>/.test(found) && !found.includes('127.0.0.1'), JSON.stringify(found));
MARKUP.puts(`<i onclick="tell('RAN')">of</i><img src=/none onerror="tell('RAN')"><script>tell('RAN')</script><b>another &#x6F22;</b>`);
await until(() => MARKUP.gets().includes('RAN'));
put(...letter('v'));
await until(() => told.some((of) => of.startsWith('holds ')));
const held = told.find((of) => of.startsWith('holds ')) ?? '';
row('markup that another program copied is pasted here', held === 'holds <i>of</i><img src="/none"><b>another 漢</b>', held);
await until(() => told.includes('RAN'), 1500);
row('nothing of it runs', !told.includes('RAN'), held);
told = [];
put(...letter('v'), ...type('yz'));
await until(() => told.some((of) => /z(<\/b>)?$/.test(of)));
row('what is typed behind a paste comes behind it', told.some((of) => /漢(yz<\/b>|<\/b>yz)$/.test(of)), JSON.stringify(told));
told = [];
put(`move 60 ${350 + TOP}`, 'press', 'release');
await until(() => told.some((of) => of.startsWith('wrote')));
let drawn = '';
await until(() => { drawn = pixels(PICTURE.gets()); return drawn === said(350, 300, LARGE); });
row('another program has the picture that a script writes', drawn === said(350, 300, LARGE), `${drawn}; ${told}; ${/@COPYREFUSED[^\n]*/.exec(text)?.[0] ?? ''}`);
if (PICTURE.bitmap) {
  const [seen, first] = [PICTURE.bitmap(), `350x300 ${[...LARGE.subarray(0, 3)].join(' ')}`];
  row('and one that asks for a bitmap', seen === first, seen);
}
// The menu's second row over an image.
put(`move 230 ${330 + TOP}`, 'press secondary', 'release secondary', 'wait 800', `move 290 ${379 + TOP}`, 'press', 'release');
await until(() => { drawn = pixels(PICTURE.gets()); return drawn === said(3, 2, SMALL); });
row('another program has the image that is copied by the menu', drawn === said(3, 2, SMALL), drawn);
found = MARKUP.gets();
row('and markup that names it', found.includes(`<img src="http://127.0.0.1:${server.address().port}/small.png" alt="a &lt;b&gt;"/>`), found);
const TURNED = Buffer.from(SMALL).reverse();
PICTURE.puts(png(3, 2, TURNED));
await until(() => PICTURE.gets().equals(png(3, 2, TURNED)));
told = [];
put(`move 60 ${190 + TOP}`, 'press', 'release', ...letter('v'));
await until(() => told.some((of) => of.startsWith('pasted')) && told.some((of) => /^holds .*<img src="data/.test(of)));
const pasted = told.find((of) => of.startsWith('pasted')) ?? '';
row('a picture that another program copied is pasted here', pasted === `pasted image.png;image/png;Files;${said(3, 2, TURNED)}`, pasted);
row('and stands in what is edited', told.some((of) => /^holds .*<img src="data:image\/png;base64,[^"]+" alt="">/.test(of)), JSON.stringify(told).slice(0, 300));
told = [];
put(`move 350 ${330 + TOP}`, 'press', 'release');
await until(() => told.includes('focus of d'));
put(...letter('c'));
await until(() => told.includes('copy of d'));
put(...letter('v'));
await until(() => told.some((of) => of.startsWith('d gets')));
row('a type of a site is pasted where it was copied', told.includes('d gets [["a/b","x"]]'), JSON.stringify(told));
if (process.platform === 'linux') {
  // The bytes that Chrome 159 has there, and those of another type and text.
  const form = ['-selection', 'clipboard', '-target', 'chromium/x-web-custom-data'], own = Buffer.from('\x18\0\0\0\x01\0\0\0\x03\0\0\0a\0/\0b\0\0\0\x01\0\0\0x\0\0\0', 'latin1');
  const other = Buffer.from(own.toString('latin1').replace('b', 'c').replace('x\0\0\0', 'y\0\0\0'), 'latin1'), has = () => execFileSync('xclip', [...form, '-out'], { env });
  row("and is there as Chrome has it, for Chromium's browsers", own.equals(has()), has().toString('hex'));
  execFileSync('xclip', [...form, '-in'], { input: other, stdio: ['pipe', 'ignore', 'ignore'], env });
  await until(() => has().equals(other));
  put(...letter('v'));
  await until(() => told.includes('d gets [["a/c","y"]]'));
  row('and what one of those copied is pasted here', told.includes('d gets [["a/c","y"]]'), JSON.stringify(told));
}
put('close');
const stop = killsLate(host, 10000);
await ended;
clearTimeout(stop);
server.close(); server.closeAllConnections();
rmSync(profile, { recursive: true, force: true });
process.exit(rows.every(Boolean) ? 0 : 1);
