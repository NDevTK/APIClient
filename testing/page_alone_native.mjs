// A page and the solver's work on it are in two processes (host/src/solving/mod.rs): each is killed in turn, and the other goes on.
// The solver has the replies that the visit was given, so the server is asked for nothing twice. The host says which process is whose
// (`@RENDERER`), and each system's own list of processes that the solver's yields to the person's work.
//
//   node testing/page_alone_native.mjs --host <apiclient-host> [--log <file>]
"use strict";
import { execFileSync, spawn } from 'node:child_process';
import { mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { availableParallelism, tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { hostArguments, report } from './host_session.mjs';

const IS_MAC = process.platform === 'darwin';
const args = hostArguments('page_alone_native.mjs', ['host'], ' [--log <file>]');
// The reply decides what the page writes, and paths without end keep the solver at work.
const PAGE = `<!doctype html><body style="margin:0"><div style="height:1000px;background:#c80000"></div><div style="height:2000px;background:#00c800"></div>
<script>fetch('/words').then((r) => r.json()).then((w) => { document.body.insertAdjacentHTML('beforeend', w.before + decodeURIComponent(location.hash)); });
const q = new URLSearchParams(location.search); let n = 0; for (let i = 0; i < 1e9; i++) if (q.get('k' + i)) n++; else if (i > 40) break;</script>`;
const asked = [];
const server = createServer((req, res) => {
  asked.push(req.url);
  const is = req.url === '/words';
  setTimeout(() => {
    res.writeHead(200, { 'Content-Type': is ? 'application/json' : 'text/html' });
    res.end(is ? '{"before":"<p>words"}' : req.url === '/busy' ? BUSY : PAGE);
  }, is ? 300 : 0);
});
await new Promise((r) => server.listen(0, '127.0.0.1', r));
const dir = mkdtempSync(join(tmpdir(), 'window-'));
const env = Object.fromEntries(Object.entries(process.env).filter(([k]) => !/^https?_proxy$/i.test(k)));

// A page that computes without end, as each path of it does in the solver.
const BUSY = '<!doctype html><body><script>setTimeout(() => { for (let n = 0; ; n++); }, 500)</script>';

// The priority of each process of the machine by its number, which is greater for the one that comes first. macOS says for a thread what it had when it
// last ran, which falls with the work it did, so there the row is what each got of a machine that is full.
function priorities() {
  if (process.platform === 'linux') {
    return new Map(readdirSync('/proc').filter((p) => /^\d+$/.test(p)).flatMap((pid) => {
      try {
        const stat = readFileSync(`/proc/${pid}/stat`, 'latin1'), fields = stat.slice(stat.lastIndexOf(')') + 2).split(' ');
        return [[Number(pid), -Number(fields[16])]];
      } catch { return []; }
    }));
  }
  const lines = execFileSync('powershell', ['-NoProfile', '-Command',
    'Get-CimInstance Win32_Process | ForEach-Object { "$($_.ProcessId) $($_.Priority)" }'], { encoding: 'utf8' });
  return new Map(lines.split(/\r?\n/).flatMap((line) => {
    const of = /^\s*(\d+)\s+(\d+)/.exec(line);
    return of ? [[Number(of[1]), Number(of[2])]] : [];
  }));
}
function pixel(name, x, y) {
  const bytes = readFileSync(join(dir, name)), [head, width] = /^P6\s(\d+)\s\d+\s255\s/.exec(bytes.subarray(0, 40).toString('latin1'));
  const at = head.length + 3 * (y * Number(width) + x);
  return bytes.subarray(at, at + 3).toString('hex');
}

const nap = (ms) => new Promise((r) => setTimeout(r, ms));
/* The processor's seconds that these processes had until now. */
function had(pids) {
  const lines = execFileSync('ps', ['-o', 'time=', '-p', pids.join(',')], { encoding: 'utf8' }).trim().split('\n');
  return lines.reduce((sum, line) => sum + line.trim().split(':').reduce((all, part) => 60 * all + Number(part), 0), 0);
}

/* What the page and its solver, which compute both, get in two seconds: with cores to spare, and beside twice as many others as there are cores.
 * launchd starts the browser, as it does one that a person opens: a program that the kernel holds to a class hands that down to those that it starts,
 * and a runner of GitHub's is held to the one that the solver has. */
async function shares() {
  const seed = `http://127.0.0.1:${server.address().port}/busy`, label = `apiclient.page-alone.${process.pid}`, domain = `gui/${process.getuid()}`;
  const [script, plist, log] = ['busy.script', 'busy.plist', 'busy.log'].map((name) => join(dir, name));
  const program = [resolve(args.host), '--user-data-dir', join(dir, 'busy.profile'), '--host-resolver-rules', 'MAP * 127.0.0.1', '--scripted-window', script,
    '--seed', seed];
  const text = (of) => `<string>${of.replaceAll('&', '&amp;').replaceAll('<', '&lt;')}</string>`;
  writeFileSync(script, 'wait 60000\nclose\n');
  writeFileSync(plist, `<?xml version="1.0" encoding="UTF-8"?><plist version="1.0"><dict><key>Label</key>${text(label)}<key>ProgramArguments</key>
    <array>${program.map(text).join('')}</array><key>ProcessType</key><string>Interactive</string><key>RunAtLoad</key><true/>
    <key>StandardErrorPath</key>${text(log)}</dict></plist>`);
  execFileSync('launchctl', ['bootstrap', domain, plist]);
  await nap(4000);
  const all = [...readFileSync(log, 'utf8').matchAll(/@RENDERER (\{.*\})/g)].map((of) => JSON.parse(of[1])).filter((of) => of.url === seed);
  const whose = Object.entries({ visit: true, solver: false }).map(([name, is]) => [name, all.findLast((of) => of.isVisit === is)?.pids ?? []]);
  const two = async () => {
    if (whose.some(([, pids]) => !pids.length)) return {};
    const before = whose.map(([, pids]) => had(pids));
    await nap(2000);
    return Object.fromEntries(whose.map(([name, pids], at) => [name, Number((had(pids) - before[at]).toFixed(2))]));
  };
  const alone = await two();
  const others = Array.from({ length: 2 * availableParallelism() }, () => spawn(process.execPath, ['-e', 'for (;;);'], { stdio: 'ignore' }));
  await nap(500);
  const full = await two();
  console.log(execFileSync('ps', ['-axo', 'pid,ppid,pri,time,comm'], { encoding: 'utf8' }).split('\n').filter((l) => /apiclient|node|bash|unner|launchd$/.test(l)).join('\n'));
  others.forEach((of) => of.kill('SIGKILL'));
  execFileSync('launchctl', ['bootout', `${domain}/${label}`]);
  return { alone, full };
}

/* The page shown for five seconds, after which the renderer that `kill` names ends, and then scrolled. */
async function session(name, kill) {
  asked.length = 0;
  const script = join(dir, 'script');
  writeFileSync(script, ['wait 8000', 'move 100 300', 'wheel 0 1000', 'wait 1000', `picture ${join(dir, name)}`, 'close', ''].join('\n'));
  const seed = `http://127.0.0.1:${server.address().port}/`;
  const host = spawn(args.host, ['--user-data-dir', join(dir, name + '.profile'), '--host-resolver-rules', 'MAP * 127.0.0.1', '--scripted-window', script,
    '--seed', seed], { stdio: ['ignore', 'pipe', 'pipe'], env });
  let text = '', killed = 0, ranks = {};
  host.stdout.on('data', (d) => { text += d; });
  host.stderr.on('data', (d) => { text += d; });
  setTimeout(() => {
    const all = [...text.matchAll(/@RENDERER (\{.*\})/g)].map((of) => JSON.parse(of[1])).filter((of) => of.url === seed);
    const [visit, solver] = [true, false].map((is) => all.findLast((of) => of.isVisit === is)?.pids ?? []), known = IS_MAC ? new Map() : priorities();
    ranks = Object.fromEntries(Object.entries({ visit, solver }).map(([whose, pids]) => [whose, Math.max(...pids.map((pid) => known.get(pid) ?? -Infinity))]));
    for (const pid of { visit, solver }[kill] ?? []) { try { process.kill(pid, 'SIGKILL'); killed++; } catch { /* it went with the one before */ } }
  }, 5000);
  const stop = setTimeout(() => host.kill('SIGKILL'), 60000);
  const code = await new Promise((r) => host.on('close', (c, signal) => r(signal ?? c)));
  clearTimeout(stop);
  return { text, code, killed, ranks, words: asked.filter((url) => url === '/words').length, color: pixel(name, 100, 300) };
}

// Half a second at least of two with cores to spare, or the solver had nothing to do and its share says nothing.
const share = IS_MAC ? await shares() : null, yields = (of) => of.alone.solver > 0.5 && 2 * of.full.solver < of.full.visit;
const none = await session('none'), solver = await session('solver', 'solver'), page = await session('page', 'visit');
server.close();
if (args.log) writeFileSync(args.log, [none, solver, page].map((s) => s.text).join('\n==\n'));
rmSync(dir, { recursive: true, force: true });
const gone = (s) => ['SOLVERGONE', 'PAGEGONE', 'OWNGONE'].filter((name) => s.text.includes(`@${name} `)).join(' and ') || 'none';
const row = (s) => `${s.killed} killed, gone: ${gone(s)}, colour ${s.color}, status ${s.code}`;
report([
  ['the page is shown and scrolled while the solver works', none.color === '00c800' && gone(none) === 'none' && none.code === 0, row(none)],
  ['the solver finds what a reply of the visit leads to, and the server is asked once', none.text.includes('@FOUND ') && none.words === 1, `${none.words} asked`],
  ['the solver yields to the page', share ? yields(share) : none.ranks.solver < none.ranks.visit, JSON.stringify(share ?? none.ranks)],
  ['with the solver killed, the page is still there', solver.killed > 0 && solver.color === '00c800' && gone(solver) === 'SOLVERGONE' && solver.code === 0, row(solver)],
  ['with the page killed, the window says so and the solver goes on', page.killed > 0 && page.color !== '00c800' && gone(page) === 'PAGEGONE' && page.code === 0, row(page)],
]);
