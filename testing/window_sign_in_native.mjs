// What a server or a proxy asks the person for in their window, with no screen: apiclient-host --scripted-window gives a wrong password and then
// the right one, is not asked again for what lies beside it, gives none, is asked for what a page of another tab sends, and goes elsewhere without an
// answer; and by a proxy that asks. What the server heard is what Chrome 159 sends. `--pictures <dir>` keeps what the window showed.
//
//   node testing/window_sign_in_native.mjs --host <apiclient-host> [--pictures <dir>] [--log <file>]
"use strict";
import { copyFileSync, existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { hostArguments, hostSession, report } from './host_session.mjs';
import { TOP, click, go, type } from './window_places.mjs';

const args = hostArguments('window_sign_in_native.mjs', ['host'], ' [--pictures <dir>] [--log <file>]');
const RIGHT = `Basic ${Buffer.from('me:it').toString('base64')}`;
const heard = [];
const COLORS = { open: '00c800', in: 'c80000', none: '0000c8' };
const server = createServer((req, res) => {
  if (req.url === '/favicon.ico') { res.writeHead(404); return res.end(); }
  const { authorization } = req.headers, is = authorization === RIGHT;
  heard.push(`${req.url} ${authorization ? Buffer.from(authorization.slice(6), 'base64') : '-'}`);
  const page = (name, rest = '') => `<!doctype html><title>${name}</title><body style="margin:0;background:#${COLORS[name]}">${rest}`;
  const asks = req.url.startsWith('/in/') || req.url.startsWith('/other/');
  const realm = req.url.startsWith('/in/') ? 'r' : 'another';
  if (asks && !(is && realm === 'r')) {
    res.writeHead(401, { 'Content-Type': 'text/html', 'WWW-Authenticate': `Basic realm="${realm}"` });
    return res.end(page('none'));
  }
  res.writeHead(200, { 'Content-Type': 'text/html' });
  if (req.url === '/sends') return res.end(page('open', `<script>onclick = () => { const r = new XMLHttpRequest(); r.open('GET', '/other/x'); r.onload = () => fetch('/had ' + r.status); r.send(); };</script>`));
  return res.end(page(asks ? 'in' : 'open'));
});
await new Promise((r) => server.listen(0, '127.0.0.1', r));
const port = server.address().port;

const dir = mkdtempSync(join(tmpdir(), 'sign-in-')), rows = [], lines = ['wait 500', 'key F12 F12 123', 'wait 2500'];
const step = (what, acts, page, asks = false) => {
  const file = join(dir, `${rows.length}.ppm`);
  lines.push(...acts, 'wait 1200', `picture ${file}`);
  rows.push([what, file, page, asks]);
};
const at = (path) => go(`127.0.0.1:${port}${path}`), ENTER = 'key Enter Enter 13', TAB = 'key Tab Tab 9', ESCAPE = 'key Escape Escape 27';
step('a page that asks for nothing', [], 'open');
step('one that does', at('/in/one'), 'open', true);
step('asks again for a wrong one', [...type('me'), TAB, ...type('no'), ENTER], 'open', true);
// The second field, by the pointer, then the first.
step('and is there for the right one', [...click(720, TOP - 5 + 20 + 30 + 21 + 48 + 28), ...type('it'), ...click(720, TOP - 5 + 20 + 30 + 21 + 28), ...type('me'), ENTER], 'in');
step('what lies beside it is there at once', at('/in/two'), 'in');
step('another realm asks', at('/other/one'), 'in', true);
step('and says what it has where it is given none', [ESCAPE], 'none');
step('what a page sends asks', [...at('/sends'), 'wait 900', ...click(700, TOP + 600)], 'open', true);
step('and nobody is asked for a page that is left', at('/open'), 'open');
lines.push('close', 'wait 20000');
const script = join(dir, 'script');
writeFileSync(script, lines.flat().join('\n') + '\n');
const last = await hostSession(args, `http://127.0.0.1:${port}/`, { done: () => false, ms: 120000, extra: ['--scripted-window', script] });
server.close();

const seen = rows.map(([what, file, page, asks]) => {
  if (!existsSync(file)) return [what, false, 'no picture'];
  const bytes = readFileSync(file), [head, width] = /^P6\s(\d+)\s\d+\s255\s/.exec(bytes.subarray(0, 40).toString('latin1'));
  const from = head.length + 3 * ((TOP + 600) * Number(width) + 700), color = bytes.subarray(from, from + 3).toString('hex');
  if (args.pictures) copyFileSync(file, join(args.pictures, file.split(/[\\/]/).at(-1)));
  const dark = (of) => of.replace(/../g, (side) => (parseInt(side, 16) >> 1).toString(16).padStart(2, '0'));
  const wanted = asks ? dark(COLORS[page]) : COLORS[page];
  return [what, color === wanted, `${color}, and it is to be ${wanted}`];
});
rmSync(dir, { recursive: true, force: true });
const wanted = ['/ -', '/in/one -', '/in/one me:no', '/in/one me:it', '/in/two me:it', '/other/one -', '/sends -', '/other/x -', '/open -'];
seen.push(['what the server heard', heard.join() === wanted.join(), heard.join(', ')]);
seen.push(['no log has the password', !/bWU6/.test(last.text), '']);
seen.push(['the host ends', /@PROFILERELEASED/.test(last.text) && last.code === '0', `status ${last.code}`]);
if (args.log) writeFileSync(args.log, last.text);
report(seen, last);
