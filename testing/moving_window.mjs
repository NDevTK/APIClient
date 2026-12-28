/* Whether what a page moves by itself moves in the window, and whether a page that shows nothing of that rests: a window with no screen has two
 * pictures of each case, half a second apart, which differ or are the same.
 *
 *   node testing/moving_window.mjs <programs> [<case>...]
 *
 * Where the system says it (Linux), the processes of a case that rests take no time either between the two. */
import { spawn } from 'node:child_process';
import { mkdtempSync, readFileSync, readdirSync, rmSync } from 'node:fs';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';

const SPINS = 'animation: turns 1.7s linear infinite';
const style = (own, more = '') => `<!doctype html><style>
@keyframes turns { to { transform: rotate(360deg) } } @keyframes slides { from { transform: translateX(-200px) } to { transform: translateX(200px) } }
@keyframes fades { to { opacity: 0 } } @keyframes runs { to { background-position: 200px 0 } }
div { width: 80px; height: 40px; margin: 40px; background: linear-gradient(90deg, red, blue); ${own} }</style>${more || '<div></div>'}`;
const MOVES = {
  spinner: style(SPINS),
  fade: style('animation: fades 1.3s alternate infinite'),
  skeleton: style('animation: slides 1.3s infinite', '<p style="width:200px;overflow:hidden"><div></div></p>'),
  shimmer: style('animation: runs 1.3s linear infinite'),
  steps: style('animation: turns 2.4s steps(8) infinite'),
  transition: style('transition: transform 60s linear') + '<script>setTimeout(() => { document.querySelector("div").style.transform = "translateX(900px)"; }, 200);</script>',
  drawing: style('', '<svg width=90 height=90><rect width=60 height=20 x=10 y=30><animateTransform attributeName=transform type=rotate values="0 45 45;360 45 45" dur=1.7s repeatCount=indefinite /></rect></svg>'),
  'steps of a drawing': style('', '<svg width=90 height=90><circle cx=45 cy=45 r=20><animate attributeName=r values="10;20;30;40" calcMode=discrete dur=1.7s repeatCount=indefinite /></circle></svg>'),
  'a list whose page is busy': `<!doctype html><section style="height:300px;width:300px;overflow:auto">${'<p>line'.repeat(90)}</section>
<script>setTimeout(() => { const end = performance.now() + 9000; while (performance.now() < end); }, 1500);</script>`,
  script: style('', '<div></div><script>document.querySelector("div").animate([{ width: "80px" }, { width: "600px" }], 60000);</script>'),
};
// What the person does between the two pictures.
const ACTS = {
  'a list whose page is busy': ['move 100 200', 'wheel 0 120'],
};
const RESTS = {
  'no animation': style(''),
  'below the window': style(SPINS, '<p style="height:3000px"></p><div></div>'),
  'not displayed': style(`${SPINS}; display: none`),
  hidden: style(`${SPINS}; visibility: hidden`),
  paused: style(`${SPINS}; animation-play-state: paused`),
  'a drawing below the window': style('', '<p style="height:3000px"></p><svg width=90 height=90><circle cx=45 cy=45 r=20><animate attributeName=r values="10;40" dur=1.7s repeatCount=indefinite /></circle></svg>'),
  'a drawing whose animation is over': style('', '<svg width=90 height=90><circle cx=45 cy=45 r=20><animate attributeName=r values="10;40" dur=.1s fill=freeze /></circle></svg>'),
  over: style('animation: turns .1s forwards'),
  'in its delay': style('animation: turns 1s 60s infinite'),
  'cut off': style(SPINS, '<section style="height:20px;overflow:hidden"><p style="height:300px"></p><div></div></section>'),
};
const [programs, ...names] = process.argv.slice(2);
const all = { ...MOVES, ...RESTS };
if (!programs || !names.every((name) => name in all)) {
  console.error(`usage: node testing/moving_window.mjs <programs> [${Object.keys(all).join(' | ')}]...`);
  process.exit(2);
}

/* How many hundredths of a second the processes below one took, or null where the system does not say. */
function taken(root) {
  let list;
  try { list = readdirSync('/proc').filter((name) => /^\d+$/.test(name)); } catch { return null; }
  const rows = list.flatMap((pid) => {
    try {
      const said = readFileSync(`/proc/${pid}/stat`, 'latin1'), own = said.slice(said.lastIndexOf(')') + 2).split(' ');
      return [{ pid: +pid, parent: +own[1], time: +own[11] + +own[12] }];
    } catch { return []; }
  });
  const mine = new Set([root]);
  for (let size = 0; size !== mine.size;) {
    size = mine.size;
    for (const { pid, parent } of rows) if (mine.has(parent)) mine.add(pid);
  }
  return rows.filter(({ pid }) => mine.has(pid) && pid !== root).reduce((sum, { time }) => sum + time, 0);
}

async function shown(name) {
  const server = createServer((_, res) => res.writeHead(200, { 'Content-Type': 'text/html' }).end(all[name]));
  await new Promise((done) => server.listen(0, '127.0.0.1', done));
  const profile = mkdtempSync(join(tmpdir(), 'moving-')), pictures = [0, 1].map((at) => join(profile, `${at}.ppm`));
  const host = spawn(join(resolve(programs), 'apiclient-host'), ['--user-data-dir', join(profile, 'profile'), '--scripted-window', '-', '--window-size=1000,700',
    '--seed', `http://127.0.0.1:${server.address().port}/`], { stdio: ['pipe', 'ignore', 'ignore'] });
  host.stdin.on('error', () => { /* the host ended, which its code says */ });
  const ended = new Promise((done) => host.on('close', done)), wait = (time) => new Promise((done) => setTimeout(done, time));
  const late = setTimeout(() => host.kill('SIGKILL'), 60000);
  host.stdin.write(['wait 2500', `picture ${pictures[0]}`, ...(ACTS[name] ?? []), 'wait 500', `picture ${pictures[1]}`, ''].join('\n'));
  await wait(5000);
  const before = taken(host.pid);
  await wait(2000);
  const spent = before === null ? null : taken(host.pid) - before;
  host.stdin.write('close\n');
  const code = await ended;
  clearTimeout(late);
  server.close();
  let differ = null;
  try { differ = !readFileSync(pictures[0]).equals(readFileSync(pictures[1])); } catch { /* the host ended before */ }
  rmSync(profile, { recursive: true, force: true, maxRetries: 20, retryDelay: 200 });
  return { code, differ, spent };
}

/* So many hundredths of a second of two are what processes that rest may take on a machine that does other things. */
const REST = 6;
let failed = 0;
for (const name of names.length ? names : Object.keys(all)) {
  const { code, differ, spent } = await shown(name), moves = name in MOVES;
  const is = code === 0 && differ === moves && (moves || spent === null || spent <= REST);
  failed += !is;
  const work = spent === null ? '' : `, ${spent / 2} % of a processor`;
  console.log(`${is ? 'ok  ' : 'FAIL'} ${name}: ${differ === null ? 'no pictures' : differ ? 'moves' : 'stands'}${work}${code === 0 ? '' : `, the host ended with ${code}`}`);
}
process.exit(failed ? 1 : 0);
