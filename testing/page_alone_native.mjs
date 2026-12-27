// A page and the solver's work on it are in two processes (host/src/solving/mod.rs): each is killed in turn, and the other goes on.
// The solver has the replies that the visit was given, so the server is asked for nothing twice. Of a page's two renderers the solver's is
// the one that yields to the person's work, as each system's own list of processes says.
//
//   node testing/page_alone_native.mjs --host <apiclient-host> [--log <file>]
"use strict";
import { execFileSync, spawn } from 'node:child_process';
import { mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { hostArguments, report } from './host_session.mjs';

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
    res.end(is ? '{"before":"<p>words"}' : PAGE);
  }, is ? 300 : 0);
});
await new Promise((r) => server.listen(0, '127.0.0.1', r));
const dir = mkdtempSync(join(tmpdir(), 'window-'));
const env = Object.fromEntries(Object.entries(process.env).filter(([k]) => !/^https?_proxy$/i.test(k)));

// The processes of the machine: number, parent, name, and a priority that is greater for the one that comes first.
function processes() {
  if (process.platform === 'linux') {
    return readdirSync('/proc').filter((p) => /^\d+$/.test(p)).flatMap((pid) => {
      try {
        const stat = readFileSync(`/proc/${pid}/stat`, 'latin1'), at = stat.lastIndexOf(')'), fields = stat.slice(at + 2).split(' ');
        return [{ pid: Number(pid), name: stat.slice(stat.indexOf('(') + 1, at), parent: Number(fields[1]), priority: -Number(fields[16]) }];
      } catch { return []; }
    });
  }
  const lines = process.platform === 'win32'
    ? execFileSync('powershell', ['-NoProfile', '-Command',
      'Get-CimInstance Win32_Process | ForEach-Object { "$($_.ProcessId) $($_.ParentProcessId) $($_.Priority) $($_.Name)" }'], { encoding: 'utf8' })
    : execFileSync('ps', ['-axo', 'pid=,ppid=,pri=,comm='], { encoding: 'utf8' });
  return lines.split(/\r?\n/).flatMap((line) => {
    const of = /^\s*(\d+)\s+(\d+)\s+(\d+)\S*\s+(.*)$/.exec(line);
    return of ? [{ pid: Number(of[1]), parent: Number(of[2]), priority: Number(of[3]), name: of[4].split('/').pop() }] : [];
  });
}
// The renderers, which come of the host's process or of one that it started: that of the visit first, then that of the panel, which began before
// it, and the solver's last.
function renderers(host) {
  const all = processes(), found = [];
  for (let level = [host]; level.length;) {
    const next = all.filter((p) => level.includes(p.parent));
    found.push(...next);
    level = next.map((p) => p.pid);
  }
  return found.filter((p) => p.name.startsWith('apiclient-rend')).sort((a, b) => b.priority - a.priority || b.pid - a.pid);
}
function pixel(name, x, y) {
  const bytes = readFileSync(join(dir, name)), [head, width] = /^P6\s(\d+)\s\d+\s255\s/.exec(bytes.subarray(0, 40).toString('latin1'));
  const at = head.length + 3 * (y * Number(width) + x);
  return bytes.subarray(at, at + 3).toString('hex');
}

/* The page shown for five seconds, in which `kill` picks the renderers that end, and then scrolled. */
async function session(name, kill) {
  asked.length = 0;
  const script = join(dir, 'script');
  writeFileSync(script, ['wait 8000', 'move 100 300', 'wheel 0 1000', 'wait 1000', `picture ${join(dir, name)}`, 'close', ''].join('\n'));
  const host = spawn(args.host, ['--user-data-dir', join(dir, name + '.profile'), '--host-resolver-rules', 'MAP * 127.0.0.1', '--scripted-window', script,
    '--seed', `http://127.0.0.1:${server.address().port}/`], { stdio: ['ignore', 'pipe', 'pipe'], env });
  let text = '', killed = 0;
  host.stdout.on('data', (d) => { text += d; });
  host.stderr.on('data', (d) => { text += d; });
  setTimeout(() => {
    const all = renderers(host.pid), picked = { visit: all[0], solver: all.at(-1) }[kill];
    if (picked && all.length > 1) { process.kill(picked.pid, 'SIGKILL'); killed++; }
  }, 5000);
  const stop = setTimeout(() => host.kill('SIGKILL'), 60000);
  const code = await new Promise((r) => host.on('close', (c, signal) => r(signal ?? c)));
  clearTimeout(stop);
  return { text, code, killed, words: asked.filter((url) => url === '/words').length, color: pixel(name, 100, 300) };
}

const none = await session('none'), solver = await session('solver', 'solver'), page = await session('page', 'visit');
server.close();
if (args.log) writeFileSync(args.log, [none, solver, page].map((s) => s.text).join('\n==\n'));
rmSync(dir, { recursive: true, force: true });
const gone = (s) => ['SOLVERGONE', 'PAGEGONE'].filter((name) => s.text.includes(`@${name} `)).join(' and ') || 'none';
const row = (s) => `${s.killed} killed, gone: ${gone(s)}, colour ${s.color}, status ${s.code}`;
report([
  ['the page is shown and scrolled while the solver works', none.color === '00c800' && gone(none) === 'none' && none.code === 0, row(none)],
  ['the solver finds what a reply of the visit leads to, and the server is asked once', none.text.includes('@FOUND ') && none.words === 1, `${none.words} asked`],
  ['with the solver killed, the page is still there', solver.killed > 0 && solver.color === '00c800' && gone(solver) === 'SOLVERGONE' && solver.code === 0, row(solver)],
  ['with the page killed, the window says so and the solver goes on', page.killed > 0 && page.color !== '00c800' && gone(page) === 'PAGEGONE' && page.code === 0, row(page)],
]);
