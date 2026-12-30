// The question whether a site may reach this machine (Local Network Access), in a window with no screen: a page of the web asks a server of the machine,
// which has not a byte of the request before the person answered. The page comes by way of a proxy, by which it is of the web wherever the test runs, and
// the server is reached without one. Then a host without a window, whose solver has a request of its own for that server, which never comes there.
// What the pages say to their server is what their scripts got; Chrome 159 was asked the same by hand, with `--ip-address-space-overrides`.
// `--pictures <dir>` keeps what the window showed, as PPM files.
//
//   node testing/window_network_native.mjs --host <apiclient-host> [--pictures <dir>]
"use strict";
import { spawn } from 'node:child_process';
import { copyFileSync, mkdtempSync, rmSync } from 'node:fs';
import { createServer } from 'node:http';
import { connect } from 'node:net';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { hostArguments } from './host_session.mjs';
import { plainAndSecure } from './plain_and_secure.mjs';
import { TOP, click, go } from './window_places.mjs';

const args = hostArguments('window_network_native.mjs', ['host'], ' [--pictures <dir>]');
const nap = (ms) => new Promise((r) => setTimeout(r, ms));
let told = [], asked = [], connections = 0;
const own = createServer((req, res) => {
  asked.push(`${req.method} ${req.url}`);
  res.writeHead(200, { 'Access-Control-Allow-Origin': '*', 'Cache-Control': 'no-store', 'Content-Type': 'text/plain' });
  res.end('here');
}).on('connection', () => { connections++; }).on('upgrade', (req, socket) => { asked.push(`socket ${req.url}`); socket.destroy(); });
await new Promise((r) => own.listen(0, '127.0.0.1', r));
const OWN = `http://127.0.0.1:${own.address().port}`;

const PAGE = `<!doctype html><title>page</title><script>
const tell = (...of) => fetch('/told', { method: 'POST', body: of.join(' ') });
const gets = (path, how) => fetch('${OWN}/' + path, how).then((r) => r.type + ' ' + r.status, (e) => e.message);
const state = async (name = 'loopback-network') => (await navigator.permissions.query({ name })).state;
navigator.permissions.query({ name: 'loopback-network' }).then((of) => { of.onchange = () => tell('changes to', of.state); });
const acts = {
  async two() { tell('asks at', await state()); tell(...await Promise.all([gets('one'), gets('two', { mode: 'no-cors', method: 'HEAD' })]), 'at', await state()); },
  async more() { tell(await gets('more'), await gets('more', { targetAddressSpace: 'loopback' }), await gets('wrong', { targetAddressSpace: 'local' }), await state('local-network')); },
  // Each way that a page has to ask for something: what comes of it.
  async kinds() {
    const ends = (of, ...names) => Promise.race(names.map((name) => new Promise((r) => { of['on' + name] = () => r(name); })));
    const image = new Image(), script = document.createElement('script'), frame = document.createElement('iframe');
    [image.src, script.src, frame.src] = ['image', 'script', 'frame'].map((of) => '${OWN}/' + of);
    const all = [ends(image, 'load', 'error'), ends(script, 'load', 'error'), ends(frame, 'load')];
    document.documentElement.append(script, frame);
    all.push(ends(new WebSocket('${OWN}/ws'.replace('http', 'ws')), 'open', 'error'), ends(new EventSource('${OWN}/events'), 'error'));
    const worker = new Worker(URL.createObjectURL(new Blob(["fetch('${OWN}/worker').then((r) => postMessage(r.status), (e) => postMessage(e.message))"])));
    all.push(new Promise((r) => { worker.onmessage = (of) => r(of.data); }));
    navigator.sendBeacon('${OWN}/beacon', 'x');
    tell('kinds', ...await Promise.all(all));
  },
};
(async () => {
  const q = new URLSearchParams(location.search);
  if (q.get('admin') === 'yes') gets('forced');
  await acts[location.pathname.slice(1)]?.();
  tell('over');
})();</script>`;
const web = await plainAndSecure(['web.test', 'other.test'], () => (req, res) => {
  let body = '';
  req.on('data', (of) => { body += of; }).on('end', () => {
    if (req.url === '/told') { told.push(body); return res.end(); }
    res.writeHead(200, { 'Content-Type': 'text/html; charset=utf-8', 'Cache-Control': 'no-store' });
    return res.end(PAGE);
  });
});
const proxy = createServer().on('connect', (req, socket) => {
  const to = connect(Number(web.port), '127.0.0.1', () => { socket.write('HTTP/1.1 200 OK\r\n\r\n'); to.pipe(socket).pipe(to); });
  [to, socket].forEach((of) => of.on('error', () => { to.destroy(); socket.destroy(); }));
});
await new Promise((r) => proxy.listen(0, '127.0.0.1', r));
const A = `https://web.test:${web.port}`, B = `https://other.test:${web.port}`;
const until = async (is, ms = 15000) => { for (const end = Date.now() + ms; !is() && Date.now() < end;) await nap(50); return is(); };

const profile = mkdtempSync(join(tmpdir(), 'network-'));
const env = { ...process.env, https_proxy: `http://127.0.0.1:${proxy.address().port}`, no_proxy: '127.0.0.1' };
for (const k of ['HTTPS_PROXY', 'HTTP_PROXY', 'NO_PROXY', 'http_proxy']) delete env[k];
let host, text = '', ended;
const starts = (address, more) => {
  text = '';
  host = spawn(args.host, ['--user-data-dir', profile, ...web.host, ...more, '--seed', address], { env, stdio: ['pipe', 'ignore', 'pipe'] });
  host.stderr.on('data', (d) => { text += d; });
  ended = new Promise((r) => host.on('close', r));
};
const put = (...lines) => lines.flat().forEach((line) => host.stdin.write(`${line}\n`));
const rows = [];
const row = (name, holds, said = '') => { rows.push(holds); console.log(`  ${holds ? 'PASS' : 'FAIL'} ${name}${holds ? '' : ` (${said})`}`); };
let shots = 0;
const picture = async () => {
  if (!args.pictures) return;
  const file = join(profile, `${shots++}.ppm`);
  put(`picture ${file}`); await nap(400);
  copyFileSync(file, join(args.pictures, `network-${shots - 1}.ppm`));
};
const expects = async (name, holds) => {
  const is = await until(() => told.includes(holds));
  row(name, is, JSON.stringify(told));
  told = [];
};
const key = (name, code, number) => `key ${name} ${code} ${number}`;
const ENTER = key('Enter', 'Enter', 13), ESCAPE = key('Escape', 'Escape', 27), TAB = key('Tab', 'Tab', 9);
const ALLOW = click(675 - 20 - 42, TOP - 5 + 20 + 30 + 42 + 18 + 19);
// Two presses on the address within half a second are a double click, which takes a word of it alone.
const opens = async (address) => { await until(() => told.includes('over'), 3000); await nap(600); told = []; asked = []; put(go(address)); };
const NONE = 'Failed to fetch Failed to fetch at';

starts(`${A}/`, ['--disable-solver', '--scripted-window', '-', '--window-size=900,700']);
row('the page runs', await until(() => told.includes('over'), 30000), text.slice(-600));
await opens(`${A}/two`);
await until(() => connections > 0);
await nap(1500); await picture();
row('its requests wait at the server, which has nothing of them', connections > 0 && !asked.length && told.join() === 'asks at prompt', JSON.stringify([connections, asked, told]));
put(ESCAPE);
await expects('Escape refuses this once', `${NONE} prompt`);
await opens(`${A}/two`);
await until(() => told.includes('asks at prompt'));
await nap(1500);
put(ALLOW);
await expects('Allow has all go on that wait', 'cors 200 opaque 0 at granted');
row('and the server has them', asked.sort().join() === 'GET /one,HEAD /two', asked.join());
await opens(`${A}/more`);
await expects('the site is not asked again, and what is not where the page says fails', 'cors 200 cors 200 Failed to fetch prompt');
row('of which the server has nothing', asked.join() === 'GET /more,GET /more', asked.join());
await opens(`${A}/kinds`);
await until(() => told.some((of) => of.startsWith('kinds')));
await until(() => asked.length >= 7, 5000);
const KINDS = ['GET /events', 'GET /frame', 'GET /image', 'GET /script', 'GET /worker', 'POST /beacon', 'socket /ws'];
row('nor for any other way to ask', asked.sort().join() === KINDS.join(), JSON.stringify([asked, told]));
await opens(`${B}/two`);
await until(() => told.includes('asks at prompt'));
await nap(1500);
put(TAB, ENTER);
await expects('another site is asked for itself, and blocked', `${NONE} denied`);
await opens(`${B}/two`);
await expects('and then refused without a question', `${NONE} denied`);
row('with nothing sent', !asked.length, asked.join());
await opens(`${B}/kinds`);
await expects('whichever way it asks', 'kinds error error load error error Failed to fetch');
await nap(500);
row('with nothing sent', !asked.length, asked.join());
put('close');
await ended;

told = []; asked = [];
starts(`${A}/more`, []);
const isFound = await until(() => /@RECORD .*\/forced/.test(text), 60000);
row('control: the solver finds a request for the machine', isFound, text.slice(-600));
await nap(4000);
row('and sends nothing there, though the site may', asked.join() === 'GET /more,GET /more', asked.join());
host.kill('SIGTERM');
await ended;
own.closeAllConnections(); own.close(); proxy.close(); proxy.closeAllConnections(); web.closes();
rmSync(profile, { recursive: true, force: true });
process.exit(rows.every(Boolean) ? 0 : 1);
