// What a session of many pages costs: links between two sites, reloads and Back, thirty visits in one window. Each page
// answers a press; once it is left it tells the server that it hides, and the process of the person's that ran it is over.
// The engine processes and their memory stay level: a page come back to goes on with what its last visit left to solve.
//
//   node testing/page_visits_native.mjs --host <apiclient-host> --engine <qjs.cwasm> [--visits <n>] [--log <file>]
//
// Memory is read from /proc, on Linux alone.
import { spawn } from 'node:child_process';
import { mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';

const args = {};
for (let i = 2; i < process.argv.length; i += 2) args[process.argv[i].replace(/^--/, '')] = process.argv[i + 1];
if (!args.host || !args.engine) {
  console.log('usage: node testing/page_visits_native.mjs --host <apiclient-host> --engine <qjs.cwasm> [--visits <n>] ' +
              '[--log <file>]');
  process.exit(2);
}
const VISITS = Number(args.visits ?? 30);

let port = 0;
const told = [];
const page = (to) => `<!doctype html><title>visit</title><style>body{margin:0;height:3000px;font:16px sans-serif}
a,button{position:fixed;left:0;width:600px;height:180px}a{top:60px}button{top:260px}</style><a href="${to}">next</a>
<button onclick="navigator.sendBeacon('/lives')">press</button><p style="margin-top:500px">${'A page of some text. '.repeat(400)}
<script>addEventListener('pagehide',()=>navigator.sendBeacon('/hides'));
document.addEventListener('visibilitychange',()=>navigator.sendBeacon('/hidden'));
onload=()=>setTimeout(()=>navigator.sendBeacon('/reads'),100)</script>`;
const server = createServer((req, res) => {
  if (req.method === 'POST') { told.push(req.url.slice(1)); return res.end(); }
  const known = req.url === '/a' || req.url === '/b';
  res.writeHead(known ? 200 : 404, { 'Content-Type': 'text/html', 'Cache-Control': 'no-store' });
  res.end(known ? page(req.url === '/a' ? `http://localhost:${port}/b` : `http://127.0.0.1:${port}/a`) : '');
});
await new Promise((r) => server.listen(0, '127.0.0.1', r));
port = server.address().port;

const click = (x, y) => [`move ${x} ${y}`, 'press', 'release'];
const PRESSES = [click(200, 220), click(200, 220), click(86, 54), click(22, 54)];   // two links, a reload, Back
const BUTTON = click(200, 420);
const dir = mkdtempSync(join(tmpdir(), 'page-visits-'));
const net = join(dirname(args.host), 'apiclient-net-process' + (process.platform === 'win32' ? '.exe' : ''));
const bypass = '127.0.0.1,localhost';
const host = spawn(args.host, ['--engine', args.engine, '--net-process', net, '--user-data-dir', join(dir, 'profile'),
  '--scripted-window', '-', '--seed', `http://127.0.0.1:${port}/a`],
  { env: { ...process.env, NO_PROXY: bypass, no_proxy: bypass }, stdio: ['pipe', 'ignore', 'pipe'] });
let err = '', gone = null;
host.stderr.on('data', (d) => { err += d; });
const ended = new Promise((r) => host.on('close', (c, sig) => r(gone = sig || String(c))));
const shown = () => [...err.matchAll(/^\[host\] @SHOWN .*\n/gm)].length;
const left = () => [...err.matchAll(/^\[host\] @OBSERVEDRESULT .*\n/gm)].length;
const count = (what) => told.filter((t) => t === what).length;
const pause = (ms) => new Promise((r) => setTimeout(r, ms));
const until = async (met) => {
  for (const end = Date.now() + 60000; !met() && gone === null && Date.now() < end;) await pause(50);
  return met();
};
// The host's engine processes, and the resident memory of each in MiB: every process below it that runs as an engine and
// has none below itself, since the sandbox's init (spawn.rs's REAPER_SWITCH) is started from the engine's own command.
const engines = () => {
  const below = new Set([host.pid]), found = new Map();
  const all = readdirSync('/proc').filter((n) => /^\d+$/.test(n)).map(Number).sort((a, b) => a - b);
  for (const pid of all) {
    try {
      const status = readFileSync(`/proc/${pid}/status`, 'utf8');
      const parent = Number(/^PPid:\s*(\d+)/m.exec(status)[1]);
      if (!below.has(parent)) continue;
      found.delete(parent);
      below.add(pid);
      const line = readFileSync(`/proc/${pid}/cmdline`, 'utf8').split('\0');
      if (line.includes('--type=engine')) found.set(pid, Math.round(Number(/^VmRSS:\s*(\d+)/m.exec(status)?.[1] ?? 0) / 1024));
    } catch (e) { if (!['ENOENT', 'ESRCH'].includes(e.code)) throw e; }
  }
  return [...found.values()];
};

const seen = [];
const visit = async (press) => {
  await pause(500);
  if (press) host.stdin.write(press.map((a) => a + '\n').join(''));
  const n = seen.length + 1;
  const up = await until(() => count('reads') >= n && shown() >= n);
  await pause(500);
  host.stdin.write(BUTTON.map((a) => a + '\n').join(''));
  const lives = await until(() => count('lives') >= n);
  const over = await until(() => left() >= n - 1 && count('hides') >= n - 1 && count('hidden') >= n - 1);
  const e = engines();
  seen.push({ ok: up && lives && over, engines: e.length, largest: Math.max(...e) });
  console.log(`  visit ${n}: ${up ? 'shown' : 'not shown'}, ${lives ? 'answers' : 'does not answer'}, ${left()} ended, ` +
              `${e.length} engine processes, ${e.reduce((a, b) => a + b, 0)} MiB [${e.join(' ')}]`);
  return seen.at(-1).ok;
};
if (await visit(null)) while (seen.length < VISITS && await visit(PRESSES[(seen.length - 1) % PRESSES.length]));
if (gone === null) host.stdin.write('close\n');
const stop = setTimeout(() => host.kill('SIGKILL'), 120000);
const code = await ended;
clearTimeout(stop);
server.close();
if (args.log) writeFileSync(args.log, err);
rmSync(dir, { recursive: true, force: true });
const lost = err.split('\n').filter((l) => l.includes('@INSTANCEGONE') || l.includes('@E ')).map((l) => l.slice(0, 400));
// The person's page, the solver of each of the two pages, and one that is written down as its page is come back to.
const MOST = 4;
// How large a solver is at one visit is how far it came by then, a few times the smallest, so the halves of the session are
// compared and no visit by itself.
const mean = (visits) => Math.round(visits.reduce((sum, v) => sum + v.largest, 0) / visits.length);
const half = seen.length >> 1, [early, late] = [mean(seen.slice(0, half)), mean(seen.slice(half))];
const again = [...err.matchAll(/^\[host\] @RESIDUE .*\n/gm)].length;
const rows = [
  [`${VISITS} pages are shown, answer a press and end once left`, seen.length === VISITS && seen.every((v) => v.ok), `${seen.length}`],
  ['each page tells of its hiding once', count('hides') === seen.length && count('hidden') === seen.length,
   `${count('hides')} pagehide, ${count('hidden')} visibilitychange`],
  [`at most ${MOST} engine processes at any visit`, seen.every((v) => v.engines <= MOST), `${seen.map((v) => v.engines).join(' ')}`],
  ['the largest is on average no more than a quarter larger in the later half of the visits', late <= early * 1.25, `${early}, then ${late} MiB`],
  ['a page come back to goes on with its own frontier', again > 0, `${again} resumed`],
  ['the session ends with status 0 and loses no instance', code === '0' && lost.length === 0, `status ${code}; ${JSON.stringify(lost)}`],
];
for (const [what, ok, detail] of rows) console.log(`  ${ok ? 'PASS' : 'FAIL'} ${what} (${detail})`);
process.exit(rows.every((r) => r[1]) ? 0 : 1);
