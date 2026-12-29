// How large the window is that a page finds as it loads, with no screen: apiclient-host --scripted-window starts again and again, and the
// first script of the page says its size, which has to be the one that it has from then on. With the solver panel open, with none, and shut
// by the person in the session before.
//
//   node testing/window_size_native.mjs --host <apiclient-host> [--starts <25>]
"use strict";
import { spawn } from 'node:child_process';
import { mkdtempSync, rmSync } from 'node:fs';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { hostArguments, killsLate, report } from './host_session.mjs';
import { TOP } from './window_places.mjs';

const args = hostArguments('window_size_native.mjs', ['host'], ' [--starts <25>]');
const STARTS = Number(args.starts ?? 25), [WIDTH, HEIGHT] = [1300, 700];
const PAGE = `<!doctype html><script>
const size = () => [innerWidth, innerHeight, matchMedia("(min-width: 1000px)").matches];
const first = size(), later = [];
addEventListener("resize", () => later.push(size()));
setTimeout(() => fetch("/told", { method: "POST", body: JSON.stringify([first, ...later, size()]) }), 700);
</script><p>a page`;

let told = null;
const server = createServer((req, res) => {
  if (req.url !== '/told') { res.writeHead(200, { 'content-type': 'text/html' }); return res.end(PAGE); }
  let body = '';
  return req.on('data', (d) => { body += d; }).on('end', () => { told?.(JSON.parse(body)); res.end(); });
});
await new Promise((r) => server.listen(0, '127.0.0.1', r));

/* One session in this profile: what its page said, once it has done `acts`. */
async function session(profile, extra, acts = []) {
  const said = new Promise((r) => { told = r; });
  const env = Object.fromEntries(Object.entries(process.env).filter(([k]) => !/^https?_proxy$/i.test(k)));
  const host = spawn(args.host, ['--user-data-dir', profile, '--host-resolver-rules', 'MAP * 127.0.0.1', '--scripted-window', '-',
    `--window-size=${WIDTH},${HEIGHT}`, ...extra, '--seed', `http://127.0.0.1:${server.address().port}/`], { stdio: ['pipe', 'ignore', 'pipe'], env });
  host.stderr.resume();
  const ended = new Promise((r) => host.on('close', r));
  const late = setTimeout(() => told(null), 20000);
  const sizes = await said;
  clearTimeout(late);
  host.stdin.write([...acts, 'close', ''].join('\n'));
  const stop = killsLate(host, 15000);
  await ended;
  clearTimeout(stop);
  return sizes;
}

const rows = [];
/* Whether each start had one size from its first script on, and how wide that is. */
function judge(name, all, holds) {
  const kinds = [...new Set(all.map((sizes) => (sizes ?? ['nothing']).map(String).join(' then ')))];
  const same = all.filter((sizes) => sizes && new Set(sizes.map(String)).size === 1 && sizes.length === 2 && holds(sizes[0]));
  rows.push([name, same.length === all.length, `${same.length} of ${all.length}: ${kinds.join('; ')}`]);
}
const fresh = async (extra, run) => {
  const profile = mkdtempSync(join(tmpdir(), 'window-size-'));
  try { return await run((acts) => session(profile, extra, acts)); } finally { rmSync(profile, { recursive: true, force: true, maxRetries: 20, retryDelay: 100 }); }
};
const many = async (extra, times) => { const all = []; for (let i = 0; i < times; i++) all.push(await fresh(extra, (start) => start())); return all; };
const isWhole = ([width, height]) => width === WIDTH && height === HEIGHT - TOP;
judge('with the panel open', await many([], STARTS), ([width, height]) => width < WIDTH && height === HEIGHT - TOP);
judge('without a solver, whose panel is shut', await many(['--disable-solver'], STARTS), isWhole);
const [, shut, again] = await fresh([], async (start) => [await start(['key F12 F12 123', 'wait 500']), await start(['key F12 F12 123', 'wait 500']), await start()]);
judge('with the panel that the person shut in the session before', [shut], isWhole);
judge('and with the one that they opened again', [again], ([width]) => width < WIDTH);
server.close(); server.closeAllConnections();
report(rows);
