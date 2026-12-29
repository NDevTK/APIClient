// What becomes of files, in a window with no screen: apiclient-host --scripted-window follows links that have a `download` attribute, to the
// page's own origin, to another, to `data:` and to `blob:` addresses, goes to attachments and to types that no page is made of, by a link, by an
// address and in a frame, and ends one that does not come to its end. The files, their names and what the server was asked are compared
// with those of Chrome 159 for the same pages; that a page has one kept for each act of the person is Chrome's rule before it asks about more.
// `--pictures <dir>` keeps what the window showed, as PPM files.
//
//   node testing/window_downloads_native.mjs --host <apiclient-host> [--pictures <dir>] [--log <file>]
"use strict";
import { copyFileSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { hostArguments, hostSession, report } from './host_session.mjs';
import { TOP, click, go } from './window_places.mjs';

const args = hostArguments('window_downloads_native.mjs', ['host'], ' [--pictures <dir>] [--log <file>]');
const BLOB = 3 << 20;
// A click so many pixels below the page's top is on the link with that place.
const LINKS = [
  `href="/own.txt" download="mine.txt"`,
  `href="http://localhost:PORT/other.txt" download="mine.txt"`,
  `href="/attached"`,
  `href="/attached"`,
  `href="data:text/plain,of%20an%20address" download`,
  `href="#" onclick="const of = Array(${BLOB / 1024}).fill(new Uint8Array(1024).map((_, i) => i * 7)), a = document.createElement('a'); a.href = window.URL.createObjectURL(new Blob(of, { type: 'text/csv' })); a.download = 'made.csv'; a.click(); window.URL.revokeObjectURL(a.href); return false"`,
  `href="#" onclick="document.body.insertAdjacentHTML('beforeend', '<iframe src=/framed hidden></iframe>'); return false"`,
  `href="#" onclick="for (const name of ['one', 'two']) { const a = document.createElement('a'); a.href = '/twice/' + name; a.download = ''; a.click(); } return false"`,
  `href="/none" download="none.txt"`,
  `href="/slow.bin" download`,
];
const FILES = {
  '/own.txt': ['text/plain', null, 'own'], '/other.txt': ['text/plain', null, 'other'], '/attached': ['text/csv', 'attachment; filename="../re:port.csv"', 'a;b'], '/framed': ['text/html', 'attachment; filename=framed.html', 'framed'],
  '/twice/one': ['application/x-one', null, '1'], '/twice/two': ['application/x-two', null, '2'], '/typed.php?x=1': ['application/zip', null, 'PK'],
};
const asked = [];
let port, own = [];
const server = createServer((req, res) => {
  if (req.url === '/favicon.ico') { res.writeHead(404); return res.end(); }
  asked.push(req.url);
  if (req.url === '/own.txt') own = req.rawHeaders;
  if (req.url === '/links') {
    res.writeHead(200, { 'Content-Type': 'text/html; charset=utf-8' });
    const links = LINKS.map((of, i) => `<a ${of.replaceAll('PORT', port)} style="position:absolute;left:0;top:${i * 50}px;width:300px;height:40px;background:#c0c0ff">${i}</a>`);
    return res.end(`<!doctype html><title>links</title><body style="margin:0;background:#00c800">${links.join('')}`);
  }
  if (req.url === '/slow.bin') { res.writeHead(200, { 'Content-Type': 'application/octet-stream', 'Content-Length': 1 << 20 }); return res.write('x'.repeat(1 << 16)); }
  const [type, disposition, body] = FILES[req.url] ?? [];
  if (body === undefined) { res.writeHead(404); return res.end('none'); }
  res.writeHead(200, { 'Content-Type': type, ...(disposition ? { 'Content-Disposition': disposition } : {}) });
  return res.end(body);
});
await new Promise((r) => server.listen(0, r));
port = server.address().port;

const dir = mkdtempSync(join(tmpdir(), 'downloads-')), files = join(dir, 'files'), lines = ['wait 500', 'key F12 F12 123', 'wait 2500'], pictures = [];
const picture = (name) => { pictures.push(join(dir, `${pictures.length}-${name}.ppm`)); lines.push(`picture ${pictures.at(-1)}`); };
LINKS.forEach((_, i) => {
  lines.push(...click(100, TOP + i * 50 + 20), `wait ${i === 5 ? 2500 : 1000}`);
  if (i === 1 || i >= LINKS.length - 1) picture(`link${i}`);
});
// The sign of the first line, which is that of the last one.
lines.push(...click(1400 - 12 - 24, TOP - 5 + 6 + 23), 'wait 500');
picture('ended');
lines.push(...go(`127.0.0.1:${port}/typed.php?x=1`), 'wait 1500');
picture('typed');
lines.push('close', 'wait 20000');
const script = join(dir, 'script');
writeFileSync(script, lines.flat().join('\n') + '\n');
const last = await hostSession(args, `http://127.0.0.1:${port}/links`, { solves: true, done: () => false, ms: 120000, extra: ['--scripted-window', script, '--download-dir', files] });
server.closeAllConnections();
server.close();

const made = Buffer.from(Uint8Array.from({ length: BLOB }, (_, i) => i % 1024 * 7));
const wanted = { 'mine.txt': 'own', 'other.txt': 'other', '_re_port.csv': 'a;b', '_re_port (1).csv': 'a;b', 'download.txt': 'of an address', 'made.csv': made, 'framed.html': 'framed', one: '1', 'typed.zip': 'PK' };
const seen = [];
let there = [];
try { there = readdirSync(files).sort(); } catch { /* none came */ }
seen.push(['the files that are there', there.join() === Object.keys(wanted).sort().join(), there.join(', ')]);
for (const [name, bytes] of Object.entries(wanted)) {
  if (there.includes(name)) seen.push([`${name} has what was sent`, readFileSync(join(files, name)).equals(Buffer.from(bytes)), '']);
}
seen.push(['what was asked for', asked.join() === '/links,/own.txt,/other.txt,/attached,/attached,/framed,/twice/one,/none,/slow.bin,/typed.php?x=1', asked.join(', ')]);
const names = own.filter((_, i) => i % 2 === 0 && i > 2).join();
seen.push(['a link within an origin asks as in Chrome', names === 'Sec-Fetch-Site,Sec-Fetch-Mode,Sec-Fetch-Dest,Referer,User-Agent,Accept-Encoding,Accept-Language' && own[own.indexOf('Sec-Fetch-Dest') + 1] === 'empty' && own[own.indexOf('Sec-Fetch-Mode') + 1] === 'navigate', names]);
seen.push(['a page that stands there stays', !/@PAGEGONE/.test(last.text), '']);
seen.push(['the host ends', /@PROFILERELEASED/.test(last.text) && last.code === '0', `status ${last.code}`]);
if (args.pictures) for (const of of pictures) copyFileSync(of, join(args.pictures, of.split(/[\\/]/).at(-1)));
if (args.log) writeFileSync(args.log, last.text);
rmSync(dir, { recursive: true, force: true });
report(seen, last);
