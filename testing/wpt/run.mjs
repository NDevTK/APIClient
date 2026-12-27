/* Runs the web platform tests in the browser itself: a host with a profile of its own for each page, against the tests' own server.
 *
 *   node testing/wpt/run.mjs <programs> <wpt checkout> <manifest> <out.jsonl> [--at-once n] [--part i/n] <area or path>...
 *
 * <manifest> is what `wpt manifest` writes. An area is one of areas.json, and a path the beginning of a test's address, as /dom/nodes/
 * or / for all. --part has every n-th of them, for one of n machines. A line of <out.jsonl> is a page: `end` is OK, ERROR (its harness says so), TIMEOUT (as long as WPT gives it), CRASH (a process of the
 * browser ended), MEMORY (it held the most when the machine had little left), or SILENT (the page had nothing left to do and never told a result), with how many of its subtests passed. A crash
 * test has one, which passes where nothing ended. The last line counts what this runner does not run: pages that are compared as
 * pictures, or that a person has to look at or drive. The browser runs without its solver (--disable-solver).
 *
 * Residual. Not covered: pages compared as pictures, and testdriver.js, whose acts a page asks for as of a person: such a test fails.
 * The next diff has both by a window with no screen (--scripted-window). Absence shows as `reftest` in the last line. */
import { spawn } from 'node:child_process';
import { copyFileSync, createWriteStream, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { connect } from 'node:net';
import { cpus, tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const opt = { 'at-once': cpus().length, part: '1/1' }, rest = [];
for (let i = 2; i < process.argv.length; i++) {
  const a = process.argv[i];
  if (a.startsWith('--') && a.slice(2) in opt) opt[a.slice(2)] = process.argv[++i]; else rest.push(a);
}
const [programs, wpt, manifest, out, ...given] = rest;
const { areas } = JSON.parse(readFileSync(new URL('areas.json', import.meta.url), 'utf8'));
const paths = given.flatMap((g) => (g.startsWith('/') ? [g] : areas[g] ?? [null]));
const [part, parts] = opt.part.split('/').map(Number);
if (!paths.length || paths.includes(null) || !(part >= 1 && part <= parts)) { console.error('usage: node testing/wpt/run.mjs <programs> <wpt checkout> <manifest> <out.jsonl> [--at-once n] [--part i/n] <area or path>...'); process.exit(2); }

/* The addresses of a kind of tests, with whether each is a long one. One for a shell of the language alone is no page. */
function* listed(items, above = '') {
  for (const [name, below] of Object.entries(items ?? {})) {
    if (!Array.isArray(below)) { yield* listed(below, `${above}${name}/`); continue; }
    for (const [url, more] of below.slice(1)) if (!more?.jsshell) yield { url: '/' + (url ?? above + name), long: more?.timeout === 'long' };
  }
}
const { items } = JSON.parse(readFileSync(manifest, 'utf8'));
const asked = ({ url }) => paths.some((p) => url.startsWith(p));
const tests = [...[...listed(items.testharness)].filter(asked), ...[...listed(items.crashtest)].filter(asked).map((t) => ({ ...t, crash: true }))]
  .sort((a, b) => (a.url < b.url ? -1 : 1)).filter((_, i) => i % parts === part - 1);
const left = Object.fromEntries(Object.entries(items).filter(([kind]) => !['testharness', 'crashtest', 'support', 'conformancechecker', 'spec'].includes(kind))
  .map(([kind, of]) => [kind, [...listed(of)].filter(asked).length]));

const PORTS = { http: [8000, 8001], https: [8443, 8444], h2: [9000], ws: [8666], wss: [8667] };
const own = mkdtempSync(join(tmpdir(), 'wpt-')), config = join(own, 'config.json');
writeFileSync(config, JSON.stringify({ server_host: '127.0.0.1', check_subdomains: false, bind_address: true, ports: PORTS, logging: { level: 'error' } }));
copyFileSync(join(dirname(fileURLToPath(import.meta.url)), 'report.js'), join(wpt, 'resources/testharnessreport.js'));
const server = spawn('python3', ['wpt', 'serve', '--config', config], { cwd: resolve(wpt), stdio: ['ignore', 'ignore', 'inherit'], detached: true });
const stop = () => { try { process.kill(-server.pid, 'SIGTERM'); } catch { /* it ended */ } };
process.on('exit', stop);
const answers = (port) => new Promise((r) => { const s = connect(port, '127.0.0.1', () => { s.destroy(); r(true); }); s.on('error', () => r(false)); });
for (let n = 0; !(await Promise.all([8000, 8443, 9000].map(answers))).every(Boolean); n++) {
  if (n === 240) { console.error('the server of the tests does not answer'); process.exit(1); }
  await new Promise((r) => setTimeout(r, 500));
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

const SECONDS = { short: 10, long: 60 };
function visit(test) {
  return new Promise((done) => {
    const profile = mkdtempSync(join(own, 'p-')), began = Date.now(), failed = [];
    const host = spawn(join(resolve(programs), 'apiclient-host'), ['--user-data-dir', profile, '--disable-solver', '--host-resolver-rules', 'MAP * 127.0.0.1',
      '--additional-trust-anchors', join(resolve(wpt), 'tools/certs/cacert.pem'), '--seed', address(test.url)], { stdio: ['ignore', 'ignore', 'pipe'] });
    let last = '', end = null, passed = 0, total = 0, why, settle;
    const close = (as, because) => { if (end) return; end = as; why = because; host.kill('SIGKILL'); };
    open.set(host.pid, close);
    const limit = setTimeout(() => close(test.crash ? 'OK' : 'TIMEOUT'), SECONDS[test.long ? 'long' : 'short'] * 1000);
    host.stderr.on('data', (d) => {
      const lines = (last + d).split('\n');
      last = lines.pop();
      for (const l of lines) {
        if (l.startsWith('@E ')) { close('CRASH', `the host: ${l.slice(3, 400)}`); continue; }
        const record = /^\[host\] (@THREW|@PAGEGONE|@NETWORKGONE|@LOADED) (\{.*)$/.exec(l);
        if (!record) continue;
        const body = JSON.parse(record[2]);
        if (record[1] === '@LOADED') { if (test.crash) settle ??= setTimeout(() => close('OK'), 1000); continue; }
        if (record[1] !== '@THREW') { close('CRASH', body.why); continue; }
        const said = / *WPT-(FAIL|DONE) (\S+) ([^]*)$/.exec(body.what);
        if (!said) continue;
        if (said[1] === 'FAIL') { failed.push(said[3]); continue; }
        [passed, total] = said[3].split(' ').map(Number);
        close(said[2] === '0' ? 'OK' : said[2] === '2' ? 'TIMEOUT' : 'ERROR');
      }
    });
    host.on('close', (code) => {
      clearTimeout(limit); clearTimeout(settle); open.delete(host.pid);
      if (!end) [end, why] = code === 0 ? [test.crash ? 'OK' : 'SILENT'] : ['CRASH', `the host ended with ${code}`];
      if (test.crash) [passed, total] = [end === 'OK' ? 1 : 0, 1];
      rmSync(profile, { recursive: true, force: true });
      done({ test: test.url, end, passed, total, ...(test.crash && { crash: true }), ...(why && { why }), ...(failed.length && { failed }), ms: Date.now() - began });
    });
  });
}

const file = createWriteStream(out), ends = {};
let next = 0, ran = 0;
await Promise.all(Array.from({ length: Number(opt['at-once']) }, async () => {
  while (next < tests.length) {
    const came = await visit(tests[next++]);
    file.write(JSON.stringify(came) + '\n');
    ends[came.end] = (ends[came.end] ?? 0) + 1;
    if (++ran % 500 === 0) console.log(`${ran}/${tests.length} ${JSON.stringify(ends)}`);
  }
}));
file.end(JSON.stringify({ left, pages: tests.length }) + '\n');
await new Promise((r) => file.on('finish', r));
console.log(`${ran} pages: ${JSON.stringify(ends)}`);
stop();
rmSync(own, { recursive: true, force: true });
process.exit(0);
