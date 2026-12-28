// A page that does not answer the person, in the window: they are asked after 15 s as in Chrome (host/src/solving/silent.rs), over the page, and
// may wait or leave it. A page that computes for less is no reason to ask, and the box goes by itself where the page answers after all.
//
//   node testing/window_silent_native.mjs --host <apiclient-host>
"use strict";
import { spawn } from 'node:child_process';
import { mkdtempSync, rmSync } from 'node:fs';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { createInterface } from 'node:readline';
import { hostArguments, killsLate, report } from './host_session.mjs';
import { TOP, click } from './window_places.mjs';

const args = hostArguments('window_silent_native.mjs', ['host']);
const nap = (ms) => new Promise((r) => setTimeout(r, ms));
// A button that computes for so long at its first click. The box is as wide as `page_dialog::WIDTH` says, in the middle of the page's 1280 pixels,
// and each second a look at its upper left corner says whether it is there.
const BUTTON = (ms) => `<!doctype html><title>p</title><style>body { margin: 0 } button { position: absolute; left: 20px; top: 300px; width: 90px; height: 40px }</style>
<button onclick="const to = performance.now() + ${ms}; if (!self.was) { self.was = 1; while (performance.now() < to); } fetch('/told', { method: 'POST', body: 'clicked' })">go</button>
<script>fetch('/told', { method: 'POST', body: 'ready' })</script>`;
const BOX = [420, TOP + 10, 200, 60];
const WAIT = click(800, TOP + 100), EXIT = click(705, TOP + 100), EXIT_FRAME = click(705, TOP + 120);

/** Clicks the button of a page, and then does what `then` says. What was told and written, each with its second behind the click. */
async function run({ ms, isFramed = false, seconds, then = [] }) {
  const all = [];
  let began = Date.now();
  const notes = (what) => all.push([what, (Date.now() - began) / 1000]);
  const server = createServer((req, res) => {
    let told = '';
    req.on('data', (d) => { told += d; }).on('end', () => { if (told) notes(told); });
    res.writeHead(200, { 'Content-Type': 'text/html', 'Cache-Control': 'no-store' });
    const { port } = server.address();
    res.end(isFramed && req.url === '/page' ? `<!doctype html><title>whole</title><body style="margin: 0"><iframe src="http://other.test:${port}/in" style="width: 600px; height: 500px; border: 0"></iframe>` : BUTTON(ms));
  });
  await new Promise((r) => server.listen(0, '127.0.0.1', r));
  const profile = mkdtempSync(join(tmpdir(), 'window-'));
  const env = Object.fromEntries(Object.entries(process.env).filter(([k]) => !/^https?_proxy$/i.test(k)));
  const host = spawn(args.host, ['--user-data-dir', profile, '--host-resolver-rules', 'MAP * 127.0.0.1', '--disable-solver', '--scripted-window', '-', '--window-size=1280,900',
    '--seed', `http://127.0.0.1:${server.address().port}/page`], { env, stdio: ['pipe', 'ignore', 'pipe'] });
  createInterface({ input: host.stderr }).on('line', (line) => {
    if (line.startsWith('[window] @CHANGED')) notes('changed');
    if (/GONE \{/.test(line)) notes(line.slice(7, line.indexOf(' {')));
    if (line.includes('panicked at')) notes(line);
  });
  const ended = new Promise((r) => host.on('close', (code) => { all.code = code; r(); }));
  const put = (lines) => lines.forEach((line) => host.stdin.write(`${line}\nwait 40\n`));
  for (const end = Date.now() + 20000; !all.some(([what]) => what === 'ready') && Date.now() < end;) await nap(50);
  put(['drawn', `look ${BOX.join(' ')}`, 'wait 500']);
  await nap(1000);
  all.length = 0;
  began = Date.now();
  put(click(60, TOP + 320));
  for (const [second, acts] of then) { await nap(began + second * 1000 - Date.now()); all.push(['acts', second]); put(acts); }
  await nap(began + seconds * 1000 - Date.now());
  put(['close']);
  const stop = killsLate(host, 10000);
  await ended;
  clearTimeout(stop);
  server.close(); server.closeAllConnections();
  rmSync(profile, { recursive: true, force: true });
  return all;
}

const said = (all) => all.map(([what, at]) => `${what} ${at.toFixed(1)}`).join('; ');
const kinds = (all) => all.map(([what]) => what).join(' ');
const isAt = (all, place, from) => all[place]?.[1] >= from && all[place][1] < from + 6;
const [short, long, waited, framed] = await Promise.all([
  run({ ms: 9000, seconds: 20 }),
  run({ ms: 26000, seconds: 36 }),
  run({ ms: 1e9, seconds: 48, then: [[24, WAIT], [44, EXIT]] }),
  run({ ms: 1e9, seconds: 28, isFramed: true, then: [[24, EXIT_FRAME]] }),
]);
report([
  ['nobody is asked about nine seconds', kinds(short) === 'clicked', said(short)],
  ['they are asked after sixteen, until the page answers', /^changed (clicked changed|changed clicked)$/.test(kinds(long)) && isAt(long, 0, 15), said(long)],
  ['they wait, are asked once more, and leave it', /^changed acts changed changed acts( changed)* PAGEGONE( changed)*$/.test(kinds(waited).replace(/@/g, '')) && isAt(waited, 3, 39), said(waited)],
  ['each browser ends as its window is closed', [short, long, waited, framed].every(({ code }) => code === 0), [short, long, waited, framed].map(({ code }) => code).join(' ')],
  ['a frame of another site that does not answer goes alone', /^changed acts( changed)* FRAMEGONE( changed)*$/.test(kinds(framed).replace(/@/g, '')), said(framed)],
]);
