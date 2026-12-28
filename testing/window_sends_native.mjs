// What a person does with a record of the solver panel in the window: they find it by the filter, open it, and send its request with a value of their
// own. The page never asks for it, so what the server hears of it is the person's send alone. A place in the panel is found by its colour in the
// window's picture: a button that is meant first is blue, and a field that can be written in has a ground of its own.
//
//   node testing/window_sends_native.mjs --host <apiclient-host> [--picture <file.ppm>]
"use strict";
import { spawn } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { hostArguments } from './host_session.mjs';
import { type } from './window_places.mjs';

const args = hostArguments('window_sends_native.mjs', ['host'], ' [--picture <file.ppm>]');
// Beside the one that is looked for the panel has a thousand others, more of which come while the person acts.
const MANY = 1000;
const PAGE = `<!doctype html><title>Shop</title><h1>Shop</h1><script>
async function invite(email, role) { const reply = await fetch('/api/invite?notify=1', { method: 'POST', headers: { 'content-type': 'application/json' },
  body: JSON.stringify({ email, role: role || 'viewer', team: 7 }) }); return reply.json(); }
fetch('/api/me').then((reply) => reply.json()).then((me) => { if (me.admin) { const button = document.createElement('button'); button.onclick = () => invite(mail.value); document.body.append(button); } });
const at = location.hash;
${Array.from({ length: MANY }, (_, i) => `if (at === '#a${i}') fetch('/api/stock/shelf${i}/list?page=${i}', { method: 'POST', body: JSON.stringify({ id: ${i}, name: at }) });`).join('\n')}
</script>`;
const heard = [];
const server = createServer((req, res) => {
  let body = '';
  req.on('data', (part) => { body += part; }).on('end', () => {
    if (req.url.startsWith('/api/')) heard.push({ method: req.method, url: req.url, body, origin: req.headers.origin, type: req.headers['content-type'] });
    res.writeHead(200, { 'content-type': req.url === '/' ? 'text/html' : 'application/json' });
    res.end(req.url === '/' ? PAGE : req.url === '/api/me' ? '{"admin":false}' : '{"invited":true}');
  });
});
await new Promise((r) => server.listen(0, '127.0.0.1', r));
const profile = mkdtempSync(join(tmpdir(), 'window-'));
const env = Object.fromEntries(Object.entries(process.env).filter(([k]) => !/^https?_proxy$/i.test(k)));
const origin = `http://127.0.0.1:${server.address().port}`;
const host = spawn(args.host, ['--user-data-dir', profile, '--host-resolver-rules', 'MAP * 127.0.0.1', '--scripted-window', '-', '--seed', `${origin}/`], { env, stdio: ['pipe', 'ignore', 'pipe'] });
let text = '';
host.stderr.on('data', (part) => { text += part; });
const ended = new Promise((r) => host.on('close', r));
const nap = (time) => new Promise((r) => setTimeout(r, time));
const until = async (done, time = 15000) => { let found; for (const end = Date.now() + time; !(found = await done()) && Date.now() < end;) await nap(50); return found; };
const put = (...lines) => lines.forEach((line) => host.stdin.write(`${line}\n`));
const click = ([x, y]) => put(`move ${x} ${y}`, 'press', 'release');

/** The window's picture as it is now. */
let taken = 0;
async function picture() {
  const file = join(profile, `${++taken}.ppm`);
  put(`picture ${file}`);
  const read = () => { try { const of = readFileSync(file); return of.length === 1400 * 900 * 3 + 16 ? of.subarray(16) : null; } catch { return null; } };
  const found = await until(read);
  rmSync(file, { force: true });
  return found;
}
/** The middle of each run of one colour in the panel that is so wide at least, from the top on, one for all rows of pixels that it goes through. */
async function places(color, least, [left, top, right, bottom] = [762, 124, 1384, 900]) {
  const pixels = await picture(), all = [];
  for (let y = top; y < bottom; y++) {
    for (let x = left, from = left; x <= right; x++) {
      const at = 3 * (1400 * y + x);
      if (x < right && (pixels[at] << 16 | pixels[at + 1] << 8 | pixels[at + 2]) === color) continue;
      if (x - from >= least && !all.some((of) => from < of.right && x > of.left && y - of.bottom < 12 && (of.bottom = y))) all.push({ left: from, right: x, top: y, bottom: y });
      from = x + 1;
    }
  }
  // The edge of a button is a line.
  return all.filter((of) => of.bottom - of.top > 6).map((of) => [Math.round((of.left + of.right) / 2), Math.round((of.top + of.bottom) / 2)]);
}
const BLUE = 0x1a73e8, FIELD = 0xedf1f7, CHECKED = 0xfef3d6;
const first = (...of) => until(async () => (await places(...of))[0]);

/** Whether nothing dark stands in the lower half of the panel. */
async function isBare() {
  const pixels = await picture();
  for (let y = 420; y < 890; y++) for (let x = 780; x < 1380; x++) if (pixels[3 * (1400 * y + x)] < 200) return false;
  return true;
}

const rows = [], shelves = () => new Set(text.match(/\/api\/stock\/shelf\d+/g)).size;
const holds = (name, is, said = '') => { rows.push(!!is); console.log(`  ${is ? 'PASS' : 'FAIL'} ${name}${is ? '' : ` (${said || 'it does not'})`}`); };
put('resize 1400 900');
holds('the solver has the request that the page did not make', await until(() => /@RECORD [^\n]*\/api\/invite/.test(text), 60000));
console.log(`  ${await until(() => shelves() >= MANY && MANY, 90000) || shelves()} other requests are there`);
click([890, 100]);
holds('the list has a row as far down as it is seen', await until(async () => !await isBare()));
// All at once, as from a person who does not wait: another list and this one again, the filter, which is there with it alone, and the letters.
click([800, 100]);
click([890, 100]);
click([950, 146]);
put(...type('invite'));
// One row is left once all letters are in, and nothing below it.
const isOne = async () => await isBare() && (await places(CHECKED, 20)).length === 1;
const typed = performance.now(), isAlone = await until(isOne, 60000);
holds(`the filter has all letters, ${Math.round(performance.now() - typed)} ms behind them`, isAlone);
click([950, 231]);
const opens = await first(BLUE, 20, [762, 180, 1384, 225]);
holds('a word of the filter leaves the record, and a click opens it', opens);
// The button beside it copies the address, which the window says itself over the corner of the page.
put('look 420 90 300 30');
const quiet = text.length;
if (opens) click([opens[0] + 90, opens[1]]);
holds('what is copied is said on the window\'s own surface', await until(() => text.slice(quiet).includes('@CHANGED')));
if (args.picture) { put(`picture ${args.picture}.0`); await nap(300); }
if (opens) click(opens);
await nap(800);
const fields = await until(async () => { const all = await places(FIELD, 8); return all.length >= 2 && all; });
holds('the form has a field for each value', fields);
if (fields) {
  click(fields[0]);
  put('key End End 35', 'key Backspace Backspace 8', ...type('two'), 'key \\s Space 32 \\s', ...type('words'), 'key Enter Enter 13');
}
await nap(1000);
if (args.picture) put(`picture ${args.picture}`);
const sends = () => first(BLUE, 20, [762, 180, 1384, 225]);
const asked = heard.length;
click(await sends() ?? [0, 0]);
// The window asks, over all that it shows; what is pressed as it comes up is not meant for it.
await nap(1500);
put('key Escape Escape 27');
await nap(1500);
holds('nothing leaves that the person took back', heard.length === asked, JSON.stringify(heard.slice(asked)));
click(await sends() ?? [0, 0]);
await nap(1500);
if (args.picture) { put(`picture ${args.picture}.2`); await nap(300); }
const confirms = await first(BLUE, 40, [200, 300, 1200, 800]);
put('look 762 230 600 60');
if (confirms) click(confirms);
const sent = await until(() => heard[asked]);
const parsed = (body) => { try { return JSON.parse(body); } catch { return null; } };
holds('the server hears the request with what the person wrote', sent?.method === 'POST' && sent.url === '/api/invite?notify=two%20words' && sent.origin === origin && sent.type === 'application/json', JSON.stringify(sent));
holds('its body is JSON', parsed(sent?.body)?.team === 7, sent?.body);
const before = text.length;
holds('the reply stands at the top of the form', await until(() => text.slice(before - 2000).includes('@CHANGED')));
put('close');
const stop = setTimeout(() => host.kill('SIGKILL'), 10000);
await ended;
clearTimeout(stop);
server.close(); server.closeAllConnections();
rmSync(profile, { recursive: true, force: true });
const crash = /panicked at[^\n]*/.exec(text)?.[0];
if (crash) console.log(`  FAIL ${crash}`);
console.log(`${rows.filter(Boolean).length} of ${rows.length} hold`);
process.exit(rows.every(Boolean) && !crash ? 0 : 1);
