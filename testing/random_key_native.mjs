// Where the random values a page reads come from (host/src/random_key.rs, core/crypto/random_source.h). A page and a
// frame of another origin in it draw from each source of them, at once, after a while and when they are pressed; the page
// is loaded, pressed, reloaded and pressed, and then loaded in a second and a third session on the same profile, whose solving
// instances resume the last one's. The rows: each session ends within a minute of its window's closing, though the resumed
// solving asks for what no page of the session asks; no value is drawn twice, by any page, load, origin or session; the solving
// instance draws what the page it re-executes drew, and one that is resumed goes on under the key it was parked under;
// and that key stands in the profile alone, which no other user of the machine enters.
//
//   node testing/random_key_native.mjs --host <apiclient-host> --engine <qjs.cwasm> [--log <file>]
"use strict";
import { spawn } from 'node:child_process';
import { createHmac } from 'node:crypto';
import { mkdtempSync, readFileSync, readdirSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';

const args = {};
for (let i = 2; i < process.argv.length; i += 2) args[process.argv[i].replace(/^--/, '')] = process.argv[i + 1];
if (!args.host || !args.engine) {
  console.log('usage: node testing/random_key_native.mjs --host <apiclient-host> --engine <qjs.cwasm> [--log <file>]');
  process.exit(2);
}

// What each draw says: its page, when it was made, and one value of each source. The page also ticks for as long as it
// lives, so its own run still stands when the session ends and is parked.
const DRAWS = `const hex = (n) => Array.from(crypto.getRandomValues(new Uint8Array(n)), (b) => b.toString(16).padStart(2, '0')).join('');
function draw(when) {
  const form = new Response(new FormData()).headers.get('content-type').split('boundary=')[1];
  const url = URL.createObjectURL(new Blob(['x']));
  navigator.sendBeacon('/draw?' + new URLSearchParams({ of: NAME, when, at: Date.now(), math: Math.random(), values: hex(16), uuid: crypto.randomUUID(),
    blob: url.split('/').pop(), form, entry: navigation.currentEntry.key }));
}
draw('load'); setTimeout(draw, 300, 'later'); onclick = () => draw('press');`;
// The parks in `store` as another module of the engine left them: its digest, which stands beside a park and, its first eight
// bytes, in the park's own first record.
function asAnotherBuilds(store) {
  for (const f of readdirSync(store).filter((n) => statSync(join(store, n)).isFile())) {
    const park = readFileSync(join(store, f), 'latin1'), writer = park.split('\n')[1], claim = BigInt('0x' + writer.slice(0, 16)).toString();
    if (park.split(`,${claim},`).length !== 2) throw new Error('a park does not state its writer once');
    writeFileSync(join(store, f), park.replace(writer, '0'.repeat(63) + '1').replace(`,${claim},`, ',0,'), 'latin1');
  }
}
let frame = 0, session = 0;
const page = () => `<!doctype html><title>page</title><style>body{margin:0;height:900px}iframe{position:fixed;left:0;top:400px;width:600px;height:300px;border:0}</style>
<iframe src="http://localhost:${frame}/frame"></iframe><script>const NAME = 'page'; ${DRAWS}
let n = 0; setInterval(() => fetch('/tick?n=' + ++n + '&id=' + crypto.randomUUID()), 500);
const q = new URLSearchParams(location.search); for (const k of 'abcdef') if (q.get(k)) fetch('/api/' + k + '?v=' + q.get(k));</script>`;
const FRAME = `<!doctype html><title>frame</title><style>body{margin:0;height:300px}</style><script>const NAME = 'frame'; ${DRAWS}</script>`;
const drawn = [], ticks = [], forced = [];
const answer = (req, res) => {
  const u = new URL(req.url, 'http://x'), q = Object.fromEntries(u.searchParams);
  if (u.pathname === '/draw') drawn.push({ session, ...q });
  if (u.pathname.startsWith('/api/')) forced.push(`${session}:${u.pathname}`);
  if (u.pathname === '/tick') ticks.push({ session, ...q });
  const html = { '/': page, '/frame': () => FRAME }[u.pathname];
  res.writeHead(200, { 'Content-Type': html ? 'text/html' : 'application/json', 'Cache-Control': 'no-store' });
  res.end(html ? html() : '{}');
};
const listen = async () => {
  const s = createServer(answer);
  await new Promise((r) => s.listen(0, '127.0.0.1', r));
  return s;
};
const servers = [await listen(), await listen()];
const port = servers[0].address().port;
frame = servers[1].address().port;
const net = join(dirname(args.host), 'apiclient-net-process' + (process.platform === 'win32' ? '.exe' : ''));
const dir = mkdtempSync(join(tmpdir(), 'random-key-')), profile = join(dir, 'profile');

const click = (x, y) => [`move ${x} ${y}`, 'press', 'release'], PAGE = click(300, 200), INNER = click(300, 600), RELOAD = click(86, 54);
async function run() {
  session++;
  const script = join(dir, 'script'), store = join(profile, 'Default', 'Park Documents');
  // The third session meets what an update of the product meets.
  if (session === 3) asAnotherBuilds(store);
  const acts = session === 1 ? [PAGE, INNER, RELOAD, PAGE, INNER] : [PAGE, INNER];
  writeFileSync(script, ['wait 9000', ...acts.flatMap((a) => [...a, 'wait 6000']), 'close', ''].join('\n'));
  const host = spawn(args.host, ['--engine', args.engine, '--net-process', net, '--user-data-dir', profile, '--scripted-window', script,
                                 '--host-resolver-rules', 'MAP * 127.0.0.1', '--seed', `http://127.0.0.1:${port}/`],
                     { stdio: ['ignore', 'pipe', 'pipe'], env: { ...process.env, NO_PROXY: '127.0.0.1,localhost', no_proxy: '127.0.0.1,localhost' } });
  let out = '';
  host.stdout.on('data', (d) => { out += d; });
  host.stderr.on('data', (d) => { out += d; });
  let closed = 0;
  host.stderr.on('data', () => { if (!closed && out.includes('@QUITASKED')) closed = Date.now(); });
  const stop = setTimeout(() => host.kill('SIGKILL'), 240000);   // a backstop, which the status states
  const code = await new Promise((r) => host.on('close', (c, sig) => r(sig || c)));
  clearTimeout(stop);
  const ending = closed ? (Date.now() - closed) / 1000 : Infinity;
  const parks = readdirSync(store).filter((f) => statSync(join(store, f)).isFile()).map((f) => readFileSync(join(store, f), 'latin1'));
  return { code, out, ending, keys: parks.map((p) => [p.split('\n')[0], (/random-key 0 ([0-9a-f]{64})/.exec(p) ?? [])[1]]) };
}

// The `call`-th randomUUID of a path under the instance key `key`, computed from random_source.c's fields.
const mac = (key, ...parts) => parts.reduce((h, p) => h.update(p), createHmac('sha256', key)).digest();
const le32 = (n) => { const b = Buffer.alloc(4); b.writeUInt32LE(n); return b; };
function uuid(key, call) {
  const b = mac(mac(Buffer.from(key, 'hex'), 'platform'), le32(1), 'Crypto.randomUUID', Buffer.from([0]), 'p', le32(call)).subarray(0, 16);
  b[6] = b[6] & 15 | 64;
  b[8] = b[8] & 63 | 128;
  return b.toString('hex').replace(/^(.{8})(.{4})(.{4})(.{4})(.{12})$/, '$1-$2-$3-$4-$5');
}

const runs = [await run(), await run(), await run()];
servers.forEach((s) => s.close());
const mode = statSync(join(profile, 'Default')).mode & 0o777;
if (args.log) writeFileSync(args.log, runs.map((r, k) => `== session ${k + 1}\n${r.out}`).join('\n') + JSON.stringify({ drawn, ticks }, null, 1));
rmSync(dir, { recursive: true, force: true });

const rows = [];
rows.push(['each session ends with status 0', runs.every((r) => r.code === 0), runs.map((r) => r.code).join(' ')]);
rows.push(['each session ends within a minute of its window\'s closing', runs.every((r) => r.ending < 60),
           runs.map((r) => `${r.ending.toFixed(1)} s`).join(' ')]);
const made = drawn.map((d) => `${d.session}:${d.of}:${d.when}`).sort();
const due = ['1', '1', '2', '3'].flatMap((s) => ['page', 'frame'].flatMap((of) => ['load', 'later', 'press'].map((w) => `${s}:${of}:${w}`))).sort();
rows.push(['each load of the page and of the frame drew at once, later and when pressed', made.join() === due.join(), made.join(' ')]);
for (const what of ['math', 'values', 'uuid', 'blob', 'form', 'entry']) {
  // An entry's key is its document's, so a load's three draws read one.
  const all = what === 'entry' ? drawn.filter((d) => d.when === 'load') : drawn;
  const seen = all.map((d) => d[what]), twice = all.filter((d, i) => seen.indexOf(d[what]) !== i);
  rows.push([`no two draws of ${what} answered one value`, all.length > 0 && twice.length === 0,
             twice.map((d) => `${d.session}:${d.of}:${d.when}=${d[what]}`).slice(0, 4).join(' ') || `${all.length} values`]);
}
const root = (r) => (r.keys.find(([name]) => name.includes(`127.0.0.1:${port}/`)) ?? [])[1];
const [k1, k2] = runs.map(root);
const ids = (s) => new Set([...drawn.filter((d) => d.session === s && d.of === 'page').map((d) => d.uuid), ...ticks.filter((t) => t.session === s).map((t) => t.id)]);
const under = (key, s) => (key ? [...Array(400).keys()].filter((i) => ids(s).has(uuid(key, i + 1))).length : 0);
rows.push(['the solving instance has the key the page it re-executes drew under', under(k1, 1) >= 10, `${under(k1, 1)} of the first session's ids`]);
rows.push(['a resumed solving instance keeps the key it was parked under', !!k1 && k1 === k2, `keys ${k1 === k2 ? 'the same' : 'differ'}`]);
rows.push(['the pages of the later sessions do not have it', !!k1 && under(k1, 2) + under(k1, 3) === 0,
           `${under(k1, 2)} and ${under(k1, 3)} of their ${ids(2).size} and ${ids(3).size} ids`]);
rows.push(['nothing a solving instance asked on a forced path reached the server', forced.length === 0, forced.join(' ') || 'none']);
rows.push(['the third session resumed what another build parked', /"resumedBinaryDiffers":1/.test(runs[2].out), '']);
const keys = [...new Set(runs.flatMap((r) => r.keys.map((k) => k[1])).filter(Boolean))];
rows.push(['no line the host writes and no result holds a key', keys.length > 0 && keys.every((k) => runs.every((r) => !r.out.includes(k))), `${keys.length} keys`]);
if (process.platform !== 'win32') rows.push(['no other user enters the profile', mode === 0o700, `mode ${mode.toString(8)}`]);
for (const [what, ok, detail] of rows) console.log(`  ${ok ? 'PASS' : 'FAIL'} ${what} (${detail})`);
process.exit(rows.every((r) => r[1]) ? 0 : 1);
