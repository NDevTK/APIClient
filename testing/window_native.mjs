// What a person does in the window, with no screen: apiclient-host --scripted-window types an address, goes back and reloads, opens a
// request that the solver found and sends it, resizes the window and closes it; then a second session stands on the same profile.
// The rows compare what the server was asked with what the acts lead to. `--pictures <dir>` keeps what the window showed, as
// PPM files.
//
//   node testing/window_native.mjs --host <apiclient-host> [--pictures <dir>] [--log <file>]
"use strict";
import { spawn } from 'node:child_process';
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { hostArguments, report } from './host_session.mjs';

const args = hostArguments('window_native.mjs', ['host'], ' [--pictures <dir>] [--log <file>]');
const FIRST = `<!doctype html><title>first</title><script>
if (new URLSearchParams(location.search).get('admin') === 'yes') fetch('/hidden?by=1');
document.write('<p>' + decodeURIComponent(location.hash.slice(1)) + '</p>');
</script>`;
const asked = [];
const server = createServer((req, res) => {
  asked.push({ what: `${req.method} ${req.url}`, cache: req.headers['cache-control'] ?? '' });
  const page = { '/': FIRST, '/second': '<!doctype html><title>second</title><p>second' }[req.url];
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
const API = [15, 1], ADDRESS = [60, 0], BACK = [2, 0], RELOAD = [10, 0], SEND = [3, 3];
const FIND = [
  'wait 6000', ...picture('findings'), ...click(...API), 'wait 500', ...picture('requests'),
];
const ACTS = [
  ...FIND, ...click(...ADDRESS), ...type(`127.0.0.1:${port}/second`), 'key Enter Enter 13', 'wait 2000', ...picture('second'),
  ...click(...BACK), 'wait 2000', ...click(...RELOAD), 'wait 4000',
  // The first row of the list is its heading, the second the request; its detail offers to send it, and the form does.
  'key ArrowDown ArrowDown 40', 'key ArrowDown ArrowDown 40', 'key Enter Enter 13', 'wait 500', ...picture('detail'),
  ...click(...SEND), 'wait 500', ...picture('form'), ...click(...SEND), 'wait 1500', ...picture('sent'),
  'resize 700 500', 'wait 500', ...picture('small'), 'close',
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
rmSync(dir, { recursive: true, force: true });
const visits = first.asked.filter((r) => r !== 'GET /favicon.ico');
report([
  ['the first session ends with status 0', first.code === 0, `status ${first.code}`],
  ['the server was asked what the acts lead to', JSON.stringify(visits) === JSON.stringify(['GET /', 'GET /second', 'GET /', 'GET /', 'GET /hidden?by=1']), visits.join(', ')],
  ['the reload alone asks past the cache', JSON.stringify(first.caches.slice(0, 4)) === JSON.stringify(['', '', '', 'max-age=0']), JSON.stringify(first.caches)],
  ['the solver found the attack on the page', /@FOUND /.test(first.text), ''],
  ['the second session on the profile ends with status 0', second.code === 0 && second.asked.length === 1, `status ${second.code}; ${second.asked.join(', ')}`],
]);
