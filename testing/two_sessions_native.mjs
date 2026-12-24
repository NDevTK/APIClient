// Two sessions on one profile, with a person's acts and no screen: apiclient-host --scripted-window loads a loopback
// page, the script opens the solver panel and resizes the window, which are display readings the page's solving
// instance is told, follows a link and moves the mouse over the page it shows, and closes the window; then the same
// again, where that instance resumes what the first session parked. The rows pass when both sessions end with status 0,
// no instance of either is gone, the second resumes a residue, and both performed the script (the page answers a resize
// with a request that states its width, and the linked one a move with another). On Linux the
// solving engines run below the page's. Where flock(1) is
// installed, a third session starts while another process holds the park store, as a finishing host does, and its
// solving instance is seated once that lock is free. `--log` names a file for the hosts' stderr.
//
//   node testing/two_sessions_native.mjs --host <apiclient-host> --engine <qjs.cwasm> [--log <file>]
"use strict";
import { spawn, spawnSync } from 'node:child_process';
import { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { getPriority, tmpdir } from 'node:os';
import { dirname, join } from 'node:path';

const args = {};
for (let i = 2; i < process.argv.length; i += 2) args[process.argv[i].replace(/^--/, '')] = process.argv[i + 1];
if (!args.host || !args.engine) {
  console.log('usage: node testing/two_sessions_native.mjs --host <apiclient-host> --engine <qjs.cwasm> [--log <file>]');
  process.exit(2);
}

// Branches over an unknown, so the solver has a frontier to park, and states each width it is given. Its ticks carry the time
// and a random number, as a page's reports do, so no request of a later session is one the resumed solving made.
const PAGE = `<!doctype html><title>two sessions</title>
<style>a { position: absolute; left: 0; top: 100px; width: 400px; height: 100px }</style><a href="/linked">linked</a><script>
const q = new URLSearchParams(location.search);
for (const k of ['a', 'b', 'c', 'd', 'e', 'f']) if (q.get(k)) fetch('/api/' + k + '?v=' + q.get(k));
addEventListener('resize', () => fetch('/width?w=' + innerWidth));
let n = 0;
setInterval(() => fetch('/tick?n=' + ++n + '&at=' + Date.now() + '&id=' + Math.random()), 500);
fetch('/start');
</script>`;
const LINKED = `<!doctype html><title>linked</title><p>linked</p><script>
addEventListener('mousemove', () => fetch('/moved'), { once: true });
</script>`;
let widths = [], moved = 0;
const server = createServer((req, res) => {
  const u = new URL(req.url, 'http://x');
  if (u.pathname === '/width') widths.push(u.searchParams.get('w'));
  if (u.pathname === '/moved') moved++;
  const page = { '/': PAGE, '/linked': LINKED }[u.pathname];
  res.writeHead(200, { 'Content-Type': page ? 'text/html' : 'application/json', 'Cache-Control': 'no-store' });
  res.end(page ?? '{}');
});
await new Promise((r) => server.listen(0, '127.0.0.1', r));
const seed = `http://127.0.0.1:${server.address().port}/`;
const net = join(dirname(args.host), 'apiclient-net-process' + (process.platform === 'win32' ? '.exe' : ''));

const dir = mkdtempSync(join(tmpdir(), 'two-sessions-'));
const profile = join(dir, 'profile'), script = join(dir, 'script');
// The link is over (200, 220) of the window, whose toolbar is 75 pixels high.
writeFileSync(script, ['wait 8000', 'key F12 F12 123', 'wait 3000', 'resize 1200 800', 'wait 4000', 'move 200 220', 'press',
                       'release', 'wait 3000', 'move 300 400', 'wait 100', 'move 320 420', 'wait 3000', 'close', ''].join('\n'));

async function session() {
  widths = [];
  moved = 0;
  const host = spawn(args.host, ['--engine', args.engine, '--net-process', net, '--user-data-dir', profile,
                                 '--scripted-window', script, '--seed', seed],
                     { stdio: ['ignore', 'pipe', 'pipe'], env: { ...process.env, NO_PROXY: '127.0.0.1', no_proxy: '127.0.0.1' } });
  let err = '';
  host.stdout.resume();
  host.stderr.on('data', (d) => { err += d; });
  // Linux states a process's share of a busy machine in its nice value and its session's autogroup (sched(7)).
  const shares = [];
  const look = setTimeout(() => {
    for (const [, pids] of err.matchAll(/@PROCESS {"role":"engine",[^\n]*"pids":\[([\d,]+)\]/g)) {
      const at = `/proc/${pids.split(',').pop()}`;
      try {
        const nice = readFileSync(`${at}/stat`, 'latin1').split(') ').pop().split(' ')[16];
        const group = existsSync(`${at}/autogroup`) ? readFileSync(`${at}/autogroup`, 'latin1').match(/nice (-?\d+)/)[1] : nice;
        shares.push(`${nice}/${group}`);
      } catch (e) {
        if (e.code !== 'ENOENT' && e.code !== 'ESRCH') throw e;  // an engine that ended meanwhile
      }
    }
  }, 6000);
  // A backstop: a session that has not ended by then is stopped, and its status says so.
  const stop = setTimeout(() => host.kill('SIGKILL'), 180000);
  const code = await new Promise((r) => host.on('close', (c, sig) => r(sig || c)));
  clearTimeout(stop);
  clearTimeout(look);
  const said = (mark) => err.split('\n').filter((l) => l.includes(mark));
  return { code, err, widths, moved, shares, pages: said('@PAGE'), resumed: said('@RESIDUE').length, waited: said('@PARKSTORETAKEN').length,
           lost: said('@INSTANCEGONE').concat(said('@E ')).map((l) => l.slice(0, 400)) };
}

const runs = [await session(), await session()];
if (spawnSync('flock', ['--version']).status === 0) {
  const held = spawn('flock', [join(profile, 'Default', 'Park Documents Lock'), 'sleep', '12'], { stdio: 'ignore' });
  await new Promise((r) => setTimeout(r, 300));
  runs.push(await session());
  held.kill();
}
server.close();
if (args.log) writeFileSync(args.log, runs.map((r, k) => `== session ${k + 1}\n${r.err}`).join('\n'));
rmSync(dir, { recursive: true, force: true });

const rows = [];
runs.forEach((r, k) => {
  const name = `session ${k + 1}`;
  rows.push([`${name} ends with status 0 and loses no instance`, r.code === 0 && r.lost.length === 0,
             `status ${r.code}; ${JSON.stringify(r.lost)}`]);
  // The panel takes room from the page and the window shrinks, so the page saw two widths.
  rows.push([`${name}'s page saw the panel open and the window resized`, new Set(r.widths).size === 2,
             `widths ${JSON.stringify(r.widths)}`]);
  rows.push([`${name} shows the linked page`, r.pages.length === 1 && r.pages[0].includes('/linked"'), r.pages.join('; ')]);
  rows.push([`${name}'s linked page saw the mouse move`, r.moved === 1, `${r.moved} request(s)`]);
  rows.push([k === 0 ? `${name} resumes nothing` : `${name} resumes the last one's solving`, (r.resumed > 0) === (k > 0),
             `${r.resumed} residue(s)`]);
  // The third session's solving engine starts after the look.
  if (process.platform === 'linux' && k < 2) {
    const own = getPriority(), page = r.shares.filter((s) => s === `${own}/0`);
    const solving = r.shares.filter((s) => s === `${Math.max(own, 5)}/5`);
    rows.push([`${name}'s solving engines yield the cores to the page's`,
               page.length === 1 && solving.length > 0 && page.length + solving.length === r.shares.length,
               `nice and autogroup ${r.shares.join(' ')}`]);
  }
  if (k === 2) rows.push([`${name}'s solving waited for the park store`, r.waited === 1, `taken ${r.waited} time(s)`]);
});
for (const [what, ok, detail] of rows) console.log(`  ${ok ? 'PASS' : 'FAIL'} ${what} (${detail})`);
process.exit(rows.every((r) => r[1]) ? 0 : 1);
