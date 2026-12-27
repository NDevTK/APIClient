/* Runs the web platform tests in the browser itself: a host with a profile of its own for each page, against the tests' own server.
 *
 *   node testing/wpt/run.mjs <programs> <wpt checkout> <manifest> <out.jsonl> [--at-once n] [--part i/n] [--pictures <dir>] <area or path>...
 *
 * <manifest> is what `wpt manifest` writes. An area is one of areas.json, and a path the beginning of a test's address, as /dom/nodes/ or
 * / for all. --part has every n-th of them, for one of n machines, and --pictures keeps the two pictures of each comparison that fails. A
 * line of <out.jsonl> is a page: `end` is OK, ERROR (its harness says so), TIMEOUT (as long as WPT gives it), CRASH (a process of the
 * browser ended), MEMORY (it held the most when the machine had little left), or SILENT (the page had nothing left to do and never told a
 * result), with how many of its subtests passed. A crash test has one, which passes where nothing ended, and so has one that is compared
 * with another page, as pictures of the first 800 by 600 pixels of each in a window with no screen: it passes where it is like one of
 * those it names as like it, within the difference it allows, and unlike each that it names so. The last line counts what this runner does
 * not run: what a person has to look at or drive, and pages as printed. The browser runs without its solver (--disable-solver).
 *
 * A test that asks for acts as of a person (testdriver.js) has them in that window, by driver.js.
 *
 * Residual. Not covered: of testdriver.js what a person does not do at the page (permissions, cookies, windows), and touch and pen, which
 * the window has no act for: such a test fails. Absence shows as failed tests of /touch-events/ and /permissions/. */
import { spawn } from 'node:child_process';
import { copyFileSync, createWriteStream, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { createServer as createSecure } from 'node:https';
import { connect } from 'node:net';
import { cpus, tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { TOP } from '../window_places.mjs';

const opt = { 'at-once': cpus().length, part: '1/1', pictures: null }, rest = [];
for (let i = 2; i < process.argv.length; i++) {
  const a = process.argv[i];
  if (a.startsWith('--') && a.slice(2) in opt) opt[a.slice(2)] = process.argv[++i]; else rest.push(a);
}
const [programs, wpt, manifest, out, ...given] = rest;
const { areas } = JSON.parse(readFileSync(new URL('areas.json', import.meta.url), 'utf8'));
const paths = given.flatMap((g) => (g.startsWith('/') ? [g] : areas[g] ?? [null]));
const [part, parts] = opt.part.split('/').map(Number);
if (!paths.length || paths.includes(null) || !(part >= 1 && part <= parts)) { console.error('usage: node testing/wpt/run.mjs <programs> <wpt checkout> <manifest> <out.jsonl> [--at-once n] [--part i/n] [--pictures <dir>] <area or path>...'); process.exit(2); }

/* The addresses of a kind of tests, with whether each is a long one. One for a shell of the language alone is no page. */
function* listed(items, above = '') {
  for (const [name, below] of Object.entries(items ?? {})) {
    if (!Array.isArray(below)) { yield* listed(below, `${above}${name}/`); continue; }
    for (const [url, ...rest] of below.slice(1)) {
      const more = rest.pop();
      if (!more?.jsshell) yield { url: '/' + (url ?? above + name), long: more?.timeout === 'long', driven: more?.testdriver === true, ...(rest.length && { refs: rest[0], fuzzy: more?.fuzzy ?? [] }) };
    }
  }
}
const { items } = JSON.parse(readFileSync(manifest, 'utf8'));
const asked = ({ url }) => paths.some((p) => url.startsWith(p));
const ours = (tests) => tests.filter(asked).sort((a, b) => (a.url < b.url ? -1 : 1)).filter((_, i) => i % parts === part - 1);
const tests = ours([...listed(items.testharness), ...[...listed(items.crashtest)].map((t) => ({ ...t, crash: true }))]);
// Those with the same reference stand together, so that its picture is taken once.
const pictures = ours([...listed(items.reftest)]).sort((a, b) => (a.refs[0][0] < b.refs[0][0] ? -1 : 1));
const left = Object.fromEntries(Object.entries(items).filter(([kind]) => !['testharness', 'crashtest', 'reftest', 'support', 'conformancechecker', 'spec'].includes(kind))
  .map(([kind, of]) => [kind, [...listed(of)].filter(asked).length]));

const PORTS = { http: [8000, 8001], https: [8443, 8444], h2: [9000], ws: [8666], wss: [8667] };
const own = mkdtempSync(join(tmpdir(), 'wpt-')), config = join(own, 'config.json');
writeFileSync(config, JSON.stringify({ server_host: '127.0.0.1', check_subdomains: false, bind_address: true, ports: PORTS, logging: { level: 'error' } }));
for (const [ours, theirs] of [['report.js', 'testharnessreport.js'], ['driver.js', 'testdriver-vendor.js']]) {
  copyFileSync(join(dirname(fileURLToPath(import.meta.url)), ours), join(wpt, 'resources', theirs));
}
/* driver.js hears here, once for each group of acts that it asked for, that they are made. */
const made = new Map();
const isMade = (id) => { if (!made.has(id)) made.set(id, Promise.withResolvers()); return made.get(id); };
const answer = async (req, res) => {
  const id = req.url.slice(2);
  await isMade(id).promise;
  made.delete(id);
  res.writeHead(204, { 'Cache-Control': 'no-store', 'Timing-Allow-Origin': '*' }).end();
};
const certificate = (kind) => readFileSync(join(wpt, `tools/certs/web-platform.test.${kind}`));
createServer(answer).listen(8999, '127.0.0.1').unref();
createSecure({ key: certificate('key'), cert: certificate('pem') }, answer).listen(8998, '127.0.0.1').unref();
/* An act is on its way to the page by then: it goes from the window straight to the renderer, and the answer over the network. */
const REACHES = 20;
const act = ({ id, lines }, page) => {
  const said = lines.map(([kind, x, y]) => (kind === 'move' ? `move ${x} ${y + TOP}` : kind));
  for (const line of said) page.act(line);
  const waits = said.reduce((ms, line) => ms + (line.startsWith('wait ') ? Number(line.slice(5)) : 0), 0);
  page.later(waits + REACHES, () => isMade(id).resolve());
};
// The server puts a script before a file's byte order mark, which is then text of the page and no mark: here the mark stays first.
const serving = join(wpt, 'tools/serve/serve.py'), injects = 'def inject_script(html, script_tag):\n';
const marked = `${injects}    if html.startswith(b"\\xef\\xbb\\xbf"):\n        return html[:3] + inject_script(html[3:], script_tag)\n`;
const program = readFileSync(serving, 'utf8');
if (!program.includes(injects)) { console.error('the server of the tests injects scripts in another way'); process.exit(1); }
if (!program.includes(marked)) writeFileSync(serving, program.replace(injects, () => marked));
let server;
const stop = () => { if (server) try { process.kill(-server.pid, 'SIGTERM'); } catch { /* it ended */ } };
process.on('exit', stop);
for (const by of ['SIGTERM', 'SIGINT']) process.on(by, () => process.exit(1));
const answers = (port) => new Promise((r) => { const s = connect(port, '127.0.0.1', () => { s.destroy(); r(true); }); s.on('error', () => r(false)); });
/* The server of the tests, in the place of one before it, with this script first in each page. */
async function serve(script) {
  const state = async (up) => {
    for (let n = 0; !(await Promise.all([8000, 8443, 9000].map(answers))).every((is) => is === up); n++) {
      if (n === 240 || (up && server.exitCode !== null)) { console.error(`the server of the tests ${up ? 'does not answer' : 'does not end'}`); process.exit(1); }
      await new Promise((r) => setTimeout(r, 500));
    }
  };
  if (server) { stop(); await state(false); }
  else if ((await Promise.all([8000, 8443, 9000].map(answers))).some(Boolean)) { console.error('another program has the ports of the tests'); process.exit(1); }
  server = spawn('python3', ['wpt', 'serve', '--config', config, ...(script ? ['--inject-script', script] : [])],
    { cwd: resolve(wpt), stdio: ['ignore', 'ignore', 'inherit'], detached: true });
  await state(true);
}

/* As wptrunner has it: a file's name says which of the servers its page is of. */
function address(url) {
  const flags = new Set(url.split(/[?#]/)[0].split('/').pop().split('.').slice(1));
  const host = (flags.has('www') ? 'www.' : '') + 'web-platform.test';
  if (flags.has('h2')) return `https://${host}:9000${url}`;
  const secure = flags.has('https') || flags.has('serviceworker') || flags.has('serviceworker-module');
  return secure ? `https://${host}:8443${url}` : `http://${host}:8000${url}`;
}

/* The kilobytes that each process holds with all below it. */
function held() {
  const below = new Map(), own = new Map();
  for (const pid of readdirSync('/proc').filter((d) => /^\d+$/.test(d))) {
    let status;
    try { status = readFileSync(`/proc/${pid}/status`, 'utf8'); } catch { continue; } // it ended meanwhile
    const field = (name) => Number(new RegExp(`^${name}:\\s+(\\d+)`, 'm').exec(status)?.[1] ?? 0);
    own.set(Number(pid), field('RssAnon') + field('RssShmem'));
    below.set(field('PPid'), [...(below.get(field('PPid')) ?? []), Number(pid)]);
  }
  const of = (pid) => (below.get(pid) ?? []).reduce((n, child) => n + of(child), own.get(pid) ?? 0);
  return of;
}
/* Pages may together ask for more than the machine has, and a machine without memory is lost with its whole part. */
const LITTLE = 2 << 20, open = new Map();
const watch = () => {
  const free = () => Number(/^MemAvailable:\s+(\d+)/m.exec(readFileSync('/proc/meminfo', 'utf8'))[1]);
  if (free() > LITTLE || !open.size) return;
  const of = held(), [most, close] = [...open].sort(([a], [b]) => of(b) - of(a))[0];
  close('MEMORY', `its processes held ${of(most) >> 10} MB, and the machine had ${free() >> 10} MB left`);
};
setInterval(watch, 200).unref();

/* The size of the pictures, which begin below the host's toolbar. */
const [WIDTH, HEIGHT] = [800, 600];
const WINDOW = ['--scripted-window', '-'];
const SECONDS = { short: 10, long: 60 };
/* The browser at `url` in a profile of its own, until it ends: `heard` is given each record of the host's log and what it may do then, and
 * `ended` the profile before it is deleted. */
function browse(url, long, args, heard, ended = () => {}) {
  return new Promise((done) => {
    const profile = mkdtempSync(join(own, 'p-'));
    const host = spawn(join(resolve(programs), 'apiclient-host'), ['--user-data-dir', profile, '--disable-solver', '--host-resolver-rules', 'MAP * 127.0.0.1',
      '--additional-trust-anchors', join(resolve(wpt), 'tools/certs/cacert.pem'), ...args, '--seed', address(url)], { stdio: ['pipe', 'ignore', 'pipe'] });
    let last = '', end = null, why;
    const close = (as, because) => { if (end) return; end = as; why = because; host.kill('SIGKILL'); };
    open.set(host.pid, close);
    const limit = setTimeout(() => close('TIMEOUT'), SECONDS[long ? 'long' : 'short'] * 1000);
    const settled = [];
    const page = { close, later: (ms, act) => settled.push(setTimeout(act, ms)), profile, act: (line) => { if (!end) host.stdin.write(line + '\n'); } };
    // The panel beside the page closes, so that the page has the window's whole width.
    if (args.length) for (const act of ['key F12 F12 123', `resize ${WIDTH} ${TOP + HEIGHT}`, `look 0 ${TOP} ${WIDTH} ${HEIGHT}`]) page.act(act);
    host.stdin.on('error', () => { /* it ended, which `close` reads */ });
    host.stderr.on('data', (d) => {
      const lines = (last + d).split('\n');
      last = lines.pop();
      for (const l of lines) {
        if (l.startsWith('@E ')) { close('CRASH', `the host: ${l.slice(3, 400)}`); continue; }
        const record = /^\[(?:host|window)\] @(\S+) (.*)$/.exec(l);
        if (!record) continue;
        if (record[1] === 'PAGEGONE' || record[1] === 'NETWORKGONE') close('CRASH', JSON.parse(record[2]).why);
        else heard(record[1], record[2], page);
      }
    });
    host.on('close', (code) => {
      clearTimeout(limit); settled.forEach(clearTimeout); open.delete(host.pid);
      if (!end) [end, why] = code === 0 ? ['SILENT'] : ['CRASH', `the host ended with ${code}`];
      if (end === 'SILENT') ended(profile);
      rmSync(profile, { recursive: true, force: true });
      done({ end, why });
    });
  });
}

async function visit(test) {
  const failed = [];
  let passed = 0, total = 0;
  const { end, why } = await browse(test.url, test.long, test.driven ? WINDOW : [], (record, rest, page) => {
    if (record === 'LOADED' && test.crash) page.later(1000, () => page.close('OK'));
    if (record !== 'THREW') return;
    const acts = /WPT-ACTS (\{[^]*\})$/.exec(JSON.parse(rest).what);
    if (acts) { act(JSON.parse(acts[1]), page); return; }
    const said = /WPT-(FAIL|DONE) (\S+) ([^]*)$/.exec(JSON.parse(rest).what);
    if (!said) return;
    if (said[1] === 'FAIL') { failed.push(said[3]); return; }
    [passed, total] = said[3].split(' ').map(Number);
    page.close(said[2] === '0' ? 'OK' : said[2] === '2' ? 'TIMEOUT' : 'ERROR');
  });
  if (!test.crash) return { end, passed, total, why, ...(failed.length && { failed }) };
  const stands = ['OK', 'SILENT', 'TIMEOUT'].includes(end);
  return { end: stands ? 'OK' : end, passed: Number(stands), total: 1, crash: true, why };
}

/* How long a page has after its load where no script of ours says that it is drawn: what is no HTML gets none, and of HTML some cannot. */
const DRAWN = 300, SILENT = 1500;
/* A page that is ready is drawn a little later, by a thread of its own: its picture is taken when the window has shown nothing new for STILL,
 * or for BLANK where it showed nothing yet, and of one that always moves after MOVES. */
const STILL = 120, BLANK = 600, MOVES = 1500;
/* The picture of a page, as `pixels`, or how else its visit ended. */
async function pictured(url, long) {
  const isHtml = /\.html?$/.test(url.split(/[?#]/)[0]);
  let asked = false, waits = false, changed = 0, picture = null;
  const { end, why } = await browse(url, long, WINDOW, (record, rest, page) => {
    const take = () => {
      if (asked) return;
      asked = true;
      const from = Date.now();
      const look = () => {
        const now = Date.now();
        if (now - Math.max(from, changed) < (changed ? STILL : BLANK) && now - from < MOVES) { page.later(20, look); return; }
        page.act(`picture ${join(page.profile, 'picture')}`);
        page.act('close');
      };
      look();
    };
    if (record === 'CHANGED') changed = Date.now();
    if (record === 'THREW' && rest.includes('WPT-WAITS')) waits = true;
    if (record === 'THREW' && rest.includes('WPT-READY')) take();
    if (record === 'LOADED') page.later(isHtml ? SILENT : DRAWN, () => { if (!waits) take(); });
  }, (profile) => { if (asked) picture = readFileSync(join(profile, 'picture')); });
  if (end !== 'SILENT' || !picture) return { end, why };
  return { pixels: picture.subarray(picture.length - WIDTH * HEIGHT * 3) };
}
/* How many pixels differ, and by how much at most in one colour. */
function difference(a, b) {
  let most = 0, many = 0;
  if (a.equals(b)) return { most, many };
  for (let i = 0; i < a.length; i += 3) {
    const by = Math.max(Math.abs(a[i] - b[i]), Math.abs(a[i + 1] - b[i + 1]), Math.abs(a[i + 2] - b[i + 2]));
    if (by) { many++; most = Math.max(most, by); }
  }
  return { most, many };
}
const taken = new Map();
/* A reference's picture, one of the last that were taken. */
function reference(url) {
  if (!taken.has(url)) taken.set(url, pictured(url, false));
  if (taken.size > 64) taken.delete(taken.keys().next().value);
  return taken.get(url);
}
async function compare(test) {
  const ours = await pictured(test.url, test.long);
  if (!ours.pixels) return { end: ours.end, passed: 0, total: 1, picture: true, why: ours.why };
  let like = null;
  for (const [url, relation] of test.refs) {
    const theirs = await reference(url);
    if (!theirs.pixels) return { end: theirs.end, passed: 0, total: 1, picture: true, why: `the reference ${url}: ${theirs.why ?? theirs.end}` };
    const by = difference(ours.pixels, theirs.pixels), same = relation === '==';
    const [[least, most], [few, many]] = test.fuzzy.find(([of]) => of === null || [of].flat().includes(url))?.[1] ?? [[0, 0], [0, 0]];
    const equal = by.most >= least && by.most <= most && by.many >= few && by.many <= many;
    if (same) like = like === true || equal ? true : `${by.many} pixels differ from ${url}, by ${by.most} at most`;
    else if (equal) return { end: 'OK', passed: 0, total: 1, picture: true, failed: [`it is like ${url}`] };
  }
  const passed = like === null || like === true;
  if (!passed && opt.pictures) {
    const name = join(opt.pictures, test.url.slice(1).replace(/\W+/g, '_'));
    for (const [of, { pixels }] of [['ours', ours], ['reference', await reference(test.refs[0][0])]]) writeFileSync(`${name}.${of}.ppm`, Buffer.concat([Buffer.from(`P6 ${WIDTH} ${HEIGHT} 255\n`), pixels]));
  }
  return { end: 'OK', passed: Number(passed), total: 1, picture: true, ...(!passed && { failed: [like] }) };
}

const file = createWriteStream(out), ends = {};
let ran = 0;
const all = tests.length + pictures.length;
async function run(tests, one) {
  let next = 0;
  await Promise.all(Array.from({ length: Number(opt['at-once']) }, async () => {
    while (next < tests.length) {
      const test = tests[next++], began = Date.now(), { why, ...came } = await one(test);
      file.write(JSON.stringify({ test: test.url, ...came, ...(why && { why }), ms: Date.now() - began }) + '\n');
      ends[came.end] = (ends[came.end] ?? 0) + 1;
      if (++ran % 500 === 0) console.log(`${ran}/${all} ${JSON.stringify(ends)}`);
    }
  }));
}
if (tests.length) { await serve(); await run(tests, visit); }
if (pictures.length) { await serve(fileURLToPath(new URL('picture_ready.js', import.meta.url))); await run(pictures, compare); }
file.end(JSON.stringify({ left, pages: all }) + '\n');
await new Promise((r) => file.on('finish', r));
console.log(`${ran} pages: ${JSON.stringify(ends)}`);
stop();
rmSync(own, { recursive: true, force: true });
process.exit(0);
