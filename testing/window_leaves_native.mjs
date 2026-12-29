// What a page does as it is left, with no screen: apiclient-host --scripted-window goes from page to page, whose `pagehide` sends what outlives the page
// and what does not start any more, and writes a cookie and an item; leaves one that has a frame of another origin, one that never ends to hear it, and closes the
// window. What the server heard is compared, and with `--chrome` what Chrome sends for the same pages.
//
//   node testing/window_leaves_native.mjs --host <apiclient-host> [--chrome <Chrome's binary>] [--log <file>]
"use strict";
import { spawn } from 'node:child_process';
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { createServer as createMute } from 'node:net';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { hostArguments, hostSession, report } from './host_session.mjs';

const args = hostArguments('window_leaves_native.mjs', ['host'], ' [--chrome <binary>] [--log <file>]');
const GOES = 400;
// Each page leads to the next; what it says as it goes is a request of its own name.
const says = (name, more = '') => `addEventListener('pagehide', (e) => { navigator.sendBeacon('/beacon ${name} ' + [e.persisted, document.visibilityState]); ${more} });
  document.addEventListener('visibilitychange', () => navigator.sendBeacon('/hidden ${name}'));`;
const goes = (to) => `onload = () => setTimeout(() => { location = '${to}'; }, ${GOES});`;
const PAGES = {
  '/': `<script>${goes('/two')} ${says('one', `fetch('/kept', { keepalive: true, method: 'POST', body: 'x' }); fetch('/plain'); fetch('https://127.0.0.1:MUTE/mute').catch(() => {}); document.cookie = 'left=1'; localStorage.left = 'yes'; sessionStorage.left = 'too';
    setTimeout(() => navigator.sendBeacon('/late'), 0); Promise.resolve().then(() => navigator.sendBeacon('/job'));`)} fetch('/slow', { keepalive: true }); </script>`,
  '/two': `<script>navigator.sendBeacon('/found ' + [document.cookie, localStorage.left, sessionStorage.left]); ${goes('/three')} addEventListener('pagehide', () => { fetch('https://127.0.0.1:MUTE/last').catch(() => {}); });</script>`,
  '/three': `<iframe src="http://localhost:PORT/frame"></iframe><script>${goes('/four')} ${says('three')}</script>`,
  '/frame': `<script>${says('frame')}</script>`,
  '/four': `<script>${goes('/five')} ${says('four', 'for (;;) {}')}</script>`,
  '/five': `<script>onload = () => navigator.sendBeacon('/there'); ${says('five', "document.cookie = 'closed=1';")}</script>`,
};
const wanted = ['/beacon one false,visible', '/hidden one', '/kept', '/plain', '/job', '/slow', '/found left=1,yes,too', '/beacon three false,visible', '/hidden three', '/beacon frame false,visible', '/hidden frame',
  '/beacon four false,visible', '/there', '/beacon five false,visible', '/hidden five'];

// Runs them in one of the two, and says what was asked for beside the pages.
async function heard(run) {
  const all = [];
  const server = createServer((req, res) => {
    const url = decodeURIComponent(req.url), page = PAGES[url];
    if (url === '/slow') { all.push(url); return void setTimeout(() => res.end(), 700); }
    if (page) { res.writeHead(200, { 'Content-Type': 'text/html' }); return res.end(`<!doctype html>${page.replace('PORT', server.address().port).replace('MUTE', mute.address().port)}`); }
    if (url !== '/favicon.ico') all.push(url);
    res.end();
  });
  // It takes a connection and never says a word, so that no request is written to it.
  const held = new Set(), mute = createMute((socket) => { held.add(socket); socket.on('error', () => {}); });
  await new Promise((r) => server.listen(0, '127.0.0.1', r));
  await new Promise((r) => mute.listen(0, '127.0.0.1', r));
  const last = await run(`http://127.0.0.1:${server.address().port}/`, all);
  server.close();
  server.closeAllConnections();
  mute.close();
  held.forEach((socket) => socket.destroy());
  return [all, last];
}

const dir = mkdtempSync(join(tmpdir(), 'leaves-')), script = join(dir, 'script');
writeFileSync(script, ['wait 6000', 'close', 'wait 20000'].join('\n') + '\n');
const [ours, last] = await heard((address) => hostSession(args, address, { solves: true, done: () => false, ms: 60000, extra: ['--scripted-window', script] }));
const seen = [];
const compare = (who, all, wanted) => {
  seen.push([`${who}: what the pages sent as they were left`, [...all].sort().join() === [...wanted].sort().join(), all.join(', ')]);
};
compare('this browser', ours, wanted);
const observed = (name) => last.text.split('\n').findIndex((line) => line.includes('@OBSERVED') && line.includes(name));
const there = observed('/there');
// The browser hears of the last in one breath with the end of its page.
for (const name of ['/mute', '/last']) seen.push([`what no server takes is given up while the browser goes on: ${name}`, observed(name) >= 0 && observed(name) < there, `line ${observed(name)}, before ${there}`]);
seen.push(['the host ends', /@PROFILERELEASED/.test(last.text) && last.code === '0', `status ${last.code}`]);
if (args.chrome) {
  const [chrome] = await heard(async (address, all) => {
    const browser = spawn(args.chrome, ['--headless', '--disable-features=BackForwardCache', '--no-sandbox', `--user-data-dir=${join(dir, 'profile')}`, '--remote-debugging-pipe', address], { stdio: ['ignore', 'ignore', 'ignore', 'pipe', 'pipe'] });
    await new Promise((r) => setTimeout(r, 7000));
    browser.stdio[3].write(`${JSON.stringify({ id: 1, method: 'Browser.close' })}\0`);
    await new Promise((r) => browser.on('exit', r));
    return all;
  });
  // The pages of one site have one renderer there, which the fourth holds, so the fifth does not come.
  const last = ['/there', '/beacon five false,visible', '/hidden five'];
  // What is no beacon is given up at the end of the page, mostly but not always after it was sent.
  const sent = (all) => all.filter((of) => of !== '/plain');
  compare('Chrome', sent(chrome), sent(wanted).filter((of) => !last.includes(of)));
}
rmSync(dir, { recursive: true, force: true });
if (args.log) writeFileSync(args.log, last.text);
report(seen, last);
