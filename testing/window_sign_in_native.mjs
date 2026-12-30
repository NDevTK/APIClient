// What a server or a proxy asks the person for in their window, with no screen: apiclient-host --scripted-window gives a wrong password and then
// the right one, is not asked again for what lies beside it, gives none, is asked for what a page of another tab sends, and goes elsewhere without an
// answer; and by a proxy that asks. What the server heard is what Chrome 159 sends. `--pictures <dir>` keeps what the window showed.
//
//   node testing/window_sign_in_native.mjs --host <apiclient-host> [--pictures <dir>] [--log <file>]
"use strict";
import { writeFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { join } from 'node:path';
import { hostArguments, report } from './host_session.mjs';
import { nap, panelWindow, until } from './panel_window.mjs';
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
let connections = 0;
server.on('connection', () => { connections++; });
await new Promise((r) => server.listen(0, '127.0.0.1', r));
const port = server.address().port;

const rows = [], at = (path) => go(`127.0.0.1:${port}${path}`);
const { put, picture, text, close } = panelWindow(args.host, `http://127.0.0.1:${port}/`, ['--disable-solver']);
const dark = (of) => of.replace(/../g, (side) => (parseInt(side, 16) >> 1).toString(16).padStart(2, '0'));
/** Does this, and waits until the page is of the colour that it is to have, a dark one while the window asks, behind so many of the server's requests. */
async function step(what, acts, page, asks, count) {
  const began = Date.now(), said = text().length;
  let asked = 0;
  put(...acts);
  const goal = asks ? dark(COLORS[page]) : COLORS[page], from = 3 * ((TOP + 600) * 1400 + 700);
  let bytes = null, color = '';
  const is = await until(async () => {
    if (heard.length < count) return false;
    asked ||= Date.now() - began;
    bytes = await picture();
    color = bytes?.subarray(from, from + 3).toString('hex');
    return color === goal;
  });
  if (args.pictures && bytes) writeFileSync(join(args.pictures, `${rows.length}.ppm`), Buffer.concat([Buffer.from('P6\n1400 900\n255\n'), bytes]));
  const came = asked ? `the server was asked behind ${asked} ms, and the window ${bytes ? `shows ${color}` : 'gave no picture'}` : `the server never heard ${wanted[count - 1]}, on none of ${connections} connections`;
  rows.push([what, is, is ? color : `${came}, and it is to be ${goal}; behind ${Date.now() - began} ms the host wrote:\n${text().slice(said).split('\n').slice(-30).join('\n')}`]);
  // What is pressed as the question comes up is not meant for it.
  await nap(700);
}
/* What it is to hear, in its order. */
const wanted = ['/ -', '/in/one -', '/in/one me:no', '/in/one me:it', '/in/two me:it', '/other/one -', '/sends -', '/other/x -', '/open -', '/sends -', '/other/x -', '/in/one me:it'];
const ENTER = 'key Enter Enter 13', TAB = 'key Tab Tab 9', ESCAPE = 'key Escape Escape 27';
await step('a page that asks for nothing', [], 'open', false, 1);
await step('one that does', at('/in/one'), 'open', true, 2);
await step('asks again for a wrong one', [...type('me'), TAB, ...type('no'), ENTER], 'open', true, 3);
// The second field, by the pointer, then the first.
await step('and is there for the right one', [...click(700, TOP - 5 + 20 + 30 + 21 + 48 + 28), ...type('it'), ...click(700, TOP - 5 + 20 + 30 + 21 + 28), ...type('me'), ENTER], 'in', false, 4);
await step('what lies beside it is there at once', at('/in/two'), 'in', false, 5);
await step('another realm asks', at('/other/one'), 'in', true, 6);
await step('and says what it has where it is given none', [ESCAPE], 'none', false, 6);
await step('a page that sends', at('/sends'), 'open', false, 7);
await step('and what it sends asks', click(700, TOP + 600), 'open', true, 8);
await step('and nobody is asked for a page that is left', at('/open'), 'open', false, 9);
await step('that page once more', at('/sends'), 'open', false, 10);
// The question comes up between two of the keys, which are the address line's as before.
const keys = at('/in/one'), half = keys.length - 4;
await step('a question that comes up while somebody writes an address takes none of its keys, and goes with the page', [...click(700, TOP + 600), ...keys.slice(0, half), 'wait 900', ...keys.slice(half)], 'in', false, 12);
const crash = await close();
server.close();
rows.push(['what the server heard', heard.join() === wanted.join(), heard.join(', ')]);
rows.push(['no log has the password', !/bWU6/.test(text()), '']);
rows.push(['the host ends', !crash && /@PROFILERELEASED/.test(text()), crash]);
if (args.log) writeFileSync(args.log, text());
report(rows);
