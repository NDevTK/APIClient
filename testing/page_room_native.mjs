// A page the person sees grows while its solver fills what room it is given, in a memory cgroup too small for both:
// apiclient-host --scripted-window shows a loopback page whose code branches over its address and keeps something on each path;
// once the solver has had its time the page takes 50 MiB in pieces of 4 KiB and asks for /grown. The rows pass when the page
// lives, the solver is what ended, its frontier written down, and the session ends with status 0.
//
//   node testing/page_room_native.mjs --host <apiclient-host> --engine <qjs.cwasm> [--memory <MiB>] [--fill <s>] [--log <file>]
//
// `--engine-native <program>` in place of `--engine` runs the development vehicle. Linux alone, as root, since it makes the
// cgroup. `--memory` is what the host and its processes may hold together, 1000 MiB by default.
"use strict";
import { spawn } from 'node:child_process';
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmdirSync, rmSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';

const args = { memory: '1000', fill: '40' };
for (let i = 2; i < process.argv.length; i += 2) args[process.argv[i].replace(/^--/, '')] = process.argv[i + 1];
const engine = args.engine ? ['--engine', args.engine] : ['--engine-native', args['engine-native']];
if (!args.host || !engine[1]) {
  console.log('usage: node testing/page_room_native.mjs --host <apiclient-host> --engine <qjs.cwasm> [--memory <MiB>] [--fill <s>] [--log <file>]');
  process.exit(2);
}
const PAGE = `<!doctype html><title>room</title><p id=p>small</p><script>
const kept = [], q = new URLSearchParams(location.search);
for (const k of 'abcdefghijklmnopqrstuvwxyz') if (q.get(k)) kept.push(Array.from({ length: 20000 }, (_, i) => k + i));
fetch('/grow').then(() => { let n = 0; (function grow() {
  for (let i = 0; i < 256; i++) kept.push(new Uint8Array(4096).fill(i));
  if (++n < 50) return setTimeout(grow, 0);
  p.textContent = 'grown'; fetch('/grown'); })(); });
</script>`;
let grow = null, grown = 0;
const server = createServer((req, res) => {
  const page = req.url === '/';
  if (req.url === '/grown') grown++;
  const answer = () => { res.writeHead(200, { 'Content-Type': page ? 'text/html' : 'application/json', 'Cache-Control': 'no-store' }); res.end(page ? PAGE : '{}'); };
  if (req.url === '/grow' && grow === null) grow = answer; else answer();
});
await new Promise((r) => server.listen(0, '127.0.0.1', r));

const v1 = '/sys/fs/cgroup/memory', group = join(existsSync(join(v1, 'memory.limit_in_bytes')) ? v1 : '/sys/fs/cgroup', `page-room-${process.pid}`);
const limits = group.startsWith(v1) ? ['memory.limit_in_bytes', 'memory.max_usage_in_bytes'] : ['memory.max', 'memory.peak'];
mkdirSync(group);
writeFileSync(join(group, limits[0]), String(Number(args.memory) * 1024 * 1024));
const dir = mkdtempSync(join(tmpdir(), 'page-room-'));
const net = join(dirname(args.host), 'apiclient-net-process');
const host = spawn('sh', ['-c', 'echo $$ > "$0/cgroup.procs" && exec "$@"', group, args.host, ...engine, '--net-process', net, '--user-data-dir',
                          join(dir, 'profile'), '--scripted-window', '-', '--seed', `http://127.0.0.1:${server.address().port}/`],
                   { stdio: ['pipe', 'ignore', 'pipe'], env: { ...process.env, NO_PROXY: '127.0.0.1', no_proxy: '127.0.0.1' } });
let err = '', gone = null;
host.stderr.on('data', (d) => { err += d; });
const ended = new Promise((r) => host.on('close', (c, sig) => r(gone = sig || String(c))));
const settles = async (met, ms) => {
  for (const end = Date.now() + ms; !met() && gone === null && Date.now() < end;) await new Promise((r) => setTimeout(r, 50));
  return met();
};
await settles(() => grow !== null, 120000);
await settles(() => false, Number(args.fill) * 1000);
const before = err.length;
if (typeof grow === 'function') grow();
const lives = await settles(() => grown > 0, 240000);
const room = err.slice(before).split('\n').filter((l) => l.includes('@ROOM')).map((l) => l.slice(l.indexOf('{')));
if (gone === null) host.stdin.write('close\n');
const stop = setTimeout(() => host.kill('SIGKILL'), 120000);
const code = await ended;
clearTimeout(stop);
server.closeAllConnections();
server.close();
const peak = Math.round(Number(readFileSync(join(group, limits[1]), 'utf8')) / 1024 / 1024);
await settles(() => { try { rmdirSync(group); return true; } catch { return false; } }, 5000);
if (args.log) writeFileSync(args.log, err);
rmSync(dir, { recursive: true, force: true });
const lost = err.split('\n').filter((l) => l.includes('@INSTANCEGONE') || l.includes('@E ')).map((l) => l.slice(0, 300));
const parked = err.split('\n').filter((l) => l.includes('@PARKING') && l.includes('"person":false')).length;
const rows = [
  ['the page grows by 50 MiB beside its solver', lives, `peak ${peak} of ${args.memory} MiB; ${room.join(' ')}`],
  ['the solver is what gave the room', parked > 0 && room.some((l) => l.includes('"given":true')), `${parked} parked`],
  ['the session ends with status 0 and loses no instance', code === '0' && lost.length === 0, `status ${code}; ${JSON.stringify(lost)}`],
];
for (const [what, ok, detail] of rows) console.log(`  ${ok ? 'PASS' : 'FAIL'} ${what} (${detail})`);
process.exit(rows.every((r) => r[1]) ? 0 : 1);
