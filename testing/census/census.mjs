/* The standing real-site census (CLAUDE.md, Build and testing): the shipped host's run of each seed address at
 * one pushed SHA, one seed at a time at the lowest CPU priority, and the crash table, DFAIL sites and gap counts
 * those runs reached, aggregated by construct identity. That table is the capability queue.
 *
 *   node testing/census/census.mjs build <sha> <artifacts-root>
 *   node testing/census/census.mjs run <artifacts-dir> <out-dir> [--seeds <file>] [--only <id,...>]
 *        [--backstop-s <s>] [--cap-mb <MiB>] [--chrome-loads <n>]
 *   node testing/census/census.mjs table <out-dir>
 *
 * `build` freezes the SHA (engine/frozen_snapshot.sh, lane name `census`), builds `native-host` in it and copies
 * the host, the network process and the WASM engine with its stamp into <artifacts-root>/census-<sha8>; an
 * artifacts directory that already holds a stamp of that SHA is reused. `run` drives
 * `apiclient-host --engine ... --seed <url>` per seed under `nice -n 19` and `prlimit --data=<cap>:` (soft limit
 * only), after waiting for the shared cgroup's room (limit - usage + inactive file) to exceed the cap plus
 * 500 MiB. The wall backstop asks the host to stop (SIGTERM, its own park-and-print path) and, if it has not
 * ended GRACE_S later, kills its process group; each is its own terminal event, never DONE. Per seed it writes
 * <out-dir>/<id>.engine.json (the summary the table reads), <id>.result.json.gz (the last `@RESULT`) and
 * <id>.records.jsonl.gz (every record the zone and the engine wrote to stderr), then re-derives the table.
 * Before each seed's engine run, chrome_observe.cjs loads it --chrome-loads times (default 2) into
 * <out-dir>/chrome, and after the last seed oracle.mjs compares the two into <out-dir>/oracle.{json,md}.
 *
 * A crash identity is the construct's file and message, never its line: `@WHY`'s `at` file with its `cond` and
 * `reason`, `@E`'s the same, or a Rust panic's file and message, with digit runs folded to `#` so a composed
 * message's numbers do not split one construct into many. A DFAIL a release build crossed is `_instanceGaps`'s
 * siteFile and message. One run of a live site is not a measurement: the table states which seeds reached a
 * construct at this SHA, and a total is never compared across runs. */

import { spawn, spawnSync } from 'node:child_process';
import { existsSync, mkdirSync, readFileSync, readdirSync, writeFileSync, copyFileSync } from 'node:fs';
import { gzipSync } from 'node:zlib';
import { createInterface } from 'node:readline';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import os from 'node:os';

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '..', '..');
const CGROUP = process.env.CENSUS_CGROUP ||
  '/sys/fs/cgroup/memory/process_api/01a222e4-32ed-71e8-bd8e-bafa50203812/claude-code-bash';
const STORE = process.env.APICLIENT_OBJ_STORE || '/tmp/apiclient-frozen/objstore';
const CA_BUNDLE = '/etc/ssl/certs/ca-certificates.crt';
const GRACE_S = 300;

const die = (msg) => { console.error('[census] ' + msg); process.exit(2); };

/* A stop asked of the census (SIGTERM or SIGINT) is passed to the running seed's zone as its own stop request,
   that seed is recorded as `census-stopped`, and no later seed starts. */
let censusStop = false;
for (const sig of ['SIGTERM', 'SIGINT']) process.on(sig, () => { censusStop = true; });

/* MiB of room in the shared memory cgroup: its limit, less what it is charged, plus the page cache it could
   drop. Absent (null) where the cgroup files are not readable, which `run` refuses rather than guesses past. */
export function roomMiB(cg = CGROUP) {
  try {
    const lim = Number(readFileSync(join(cg, 'memory.limit_in_bytes'), 'utf8'));
    const use = Number(readFileSync(join(cg, 'memory.usage_in_bytes'), 'utf8'));
    const m = /^total_inactive_file (\d+)$/m.exec(readFileSync(join(cg, 'memory.stat'), 'utf8'));
    if (!m) return null;
    return Math.floor((lim - use + Number(m[1])) / 1048576);
  } catch { return null; }
}

/* A construct's identity: its file without the line, and its message with digit runs folded. */
export const fold = (s) => String(s).replace(/0x[0-9a-f]+/gi, '0x#').replace(/[0-9]+/g, '#');
const fileOf = (at) => String(at).replace(/:\d+(:\d+)?$/, '');

/* One stderr line as {name, body} when it is a record (`@NAME {json}`, the zone's `[host] ` prefix removed). */
function recordOf(line) {
  const m = /^(?:\[host\] )?(@[A-Z][A-Z0-9_]*) (\{.*)$/.exec(line);
  if (!m) return null;
  try { return { name: m[1], body: JSON.parse(m[2]) }; } catch { return { name: m[1], body: null, raw: m[2].slice(0, 2000) }; }
}

/* ── build ── */
function stampOf(dir) {
  const f = join(dir, 'qjs.mjs.build.json');
  return existsSync(f) ? JSON.parse(readFileSync(f, 'utf8')) : null;
}

function build(sha, artifactsRoot) {
  const full = spawnSync('git', ['-C', ROOT, 'rev-parse', '--verify', sha + '^{commit}'], { encoding: 'utf8' });
  if (full.status !== 0) die(`${sha} is not a commit here: ${full.stderr}`);
  const head = full.stdout.trim();
  const out = join(artifactsRoot, 'census-' + head.slice(0, 8));
  const have = stampOf(out);
  if (have && have.head === head && ['apiclient-host', 'apiclient-net-process', 'qjs.wasm'].every((f) => existsSync(join(out, f)))) {
    console.log(`[census] reusing ${out} (${have.assertRegime})`);
    return out;
  }
  const r = spawnSync(join(ROOT, 'engine', 'frozen_snapshot.sh'),
                      [head, 'census', 'prlimit', '--data=6442450944:', 'node', 'engine/build.mjs', 'native-host'],
                      { cwd: ROOT, stdio: 'inherit',
                        env: { ...process.env, APICLIENT_OBJ_STORE: STORE,
                               CARGO_TARGET_DIR: process.env.CARGO_TARGET_DIR || '/tmp/apiclient-frozen/census-target' } });
  const snap = join(process.env.FROZEN_SNAPSHOT_ROOT || '/tmp/apiclient-frozen', 'snap-census-' + head.slice(0, 8));
  const files = { 'apiclient-host': 'engine/host/out/apiclient-host', 'apiclient-net-process': 'engine/host/out/apiclient-net-process',
                  'qjs.wasm': 'extension/lib/qjs/qjs.wasm', 'qjs.mjs.build.json': 'extension/lib/qjs/qjs.mjs.build.json' };
  const missing = Object.values(files).filter((f) => !existsSync(join(snap, f)));
  if (missing.length) die(`the build of ${head} (exit ${r.status}) left no ${missing.join(', ')} in ${snap}`);
  mkdirSync(out, { recursive: true });
  for (const [to, from] of Object.entries(files)) copyFileSync(join(snap, from), join(out, to));
  const stamp = stampOf(out);
  if (stamp.head !== head) die(`${out}'s stamp names ${stamp.head}, not ${head}`);
  console.log(`[census] built ${head} (${stamp.assertRegime}, build exit ${r.status}) -> ${out}`);
  return out;
}

/* ── run ── */
async function waitForRoom(needMiB, id) {
  for (let waited = 0; ; waited += 30) {
    const room = roomMiB();
    if (room === null) die(`cannot read the memory cgroup at ${CGROUP}; set CENSUS_CGROUP`);
    if (room >= needMiB) return { room, waitedS: waited };
    if (waited === 0) console.log(`[census] ${id}: room ${room} MiB under ${needMiB}; waiting`);
    await new Promise((ok) => setTimeout(ok, 30000));
  }
}

async function runSeed(art, seed, outDir, backstopS, capMiB) {
  const { room, waitedS } = await waitForRoom(capMiB + 500, seed.id);
  const args = ['-n', '19', 'prlimit', `--data=${capMiB * 1048576}:`, join(art, 'apiclient-host'),
                '--engine', join(art, 'qjs.wasm'), '--store', STORE,
                '--net-process', join(art, 'apiclient-net-process'), '--ca-bundle', CA_BUNDLE, '--seed', seed.url];
  const t0 = Date.now();
  const child = spawn('nice', args, { detached: true, stdio: ['ignore', 'pipe', 'pipe'] });
  let lastResult = null, partials = 0, parkBytes = 0, otherStdout = 0;
  const records = [], counts = {}, loose = [];
  const sends = [], paid = [], declined = [], logs = [];
  let why = null, err = null, panic = null;
  const out = createInterface({ input: child.stdout, crlfDelay: Infinity });
  out.on('line', (l) => {
    if (l.startsWith('@RESULT ')) { lastResult = l.slice(8); partials++; }
    else if (l.startsWith('@PARK ')) parkBytes += l.length;
    else otherStdout++;
  });
  const errs = createInterface({ input: child.stderr, crlfDelay: Infinity });
  let panicNext = false;
  errs.on('line', (l) => {
    const r = recordOf(l);
    if (!r) {
      const p = /panicked at (.+?):\d+:\d+:?(.*)$/.exec(l);
      if (p) { panic = { file: p[1], message: p[2].trim() }; panicNext = !panic.message; }
      else if (panicNext) { panic.message = l.trim(); panicNext = false; }
      if (loose.length < 200) loose.push(l.slice(0, 2000));
      return;
    }
    counts[r.name] = (counts[r.name] || 0) + 1;
    records.push(r);
    const b = r.body || {};
    if (r.name === '@SEND') {
      const dest = (b.headers || []).find((h) => /^sec-fetch-dest:/i.test(h));
      sends.push({ order: sends.length, atMs: Date.now() - t0, method: b.method, url: b.url, hop: b.hop,
                   dest: dest ? dest.split(':')[1].trim() : null });
    } else if (r.name === '@PAID') paid.push({ method: b.method, url: b.url, destination: b.destination, provenance: b.provenance,
                                              verdict: b.verdict, detail: b.detail });
    else if (r.name === '@DECLINED') declined.push({ notice: String(b.notice).slice(0, 300), reason: b.reason });
    /* A console line's world is the pair a request carries; a build that predates it states neither (null). */
    else if (r.name === '@LOG') logs.push({ order: logs.length, level: b.level, provenance: b.provenance ?? null,
                                           pinned: b.pinned ?? null,
                                           text: Array.isArray(b.args) ? b.args.join(' ').slice(0, 400) : null });
    else if (r.name === '@WHY' && !why) why = b;
    else if (r.name === '@E' && !err) err = b;
  });
  let stopAskedS = null, killedS = null, stoppedByCensus = false;
  const timer = setInterval(() => {
    const s = (Date.now() - t0) / 1000;
    /* The stop request goes to the zone alone (nice and prlimit exec it, so it holds the child's pid): the
       engine process must keep running for the zone to park it and print the result. */
    if (stopAskedS === null && (s >= backstopS || censusStop)) {
      stopAskedS = Math.round(s); stoppedByCensus = censusStop;
      try { process.kill(child.pid, 'SIGTERM'); } catch { /* ended */ }
    }
    else if (stopAskedS !== null && killedS === null && s >= stopAskedS + GRACE_S) {
      killedS = Math.round(s); try { process.kill(-child.pid, 'SIGKILL'); } catch { /* ended */ }
    }
  }, 1000);
  const [code, signal] = await new Promise((ok) => child.on('close', (c, sg) => ok([c, sg])));
  clearInterval(timer);
  const wallS = Math.round((Date.now() - t0) / 1000);

  let result = null;
  if (lastResult !== null) { try { result = JSON.parse(lastResult); } catch (e) { result = { unparsable: String(e.message) }; } }
  const terminal = stoppedByCensus ? { kind: 'census-stopped', at: `asked to stop at ${stopAskedS}s` }
                 : terminalOf({ code, signal, why, err, panic, stopAskedS, killedS, result });
  const gaps = result && Array.isArray(result._instanceGaps) ? result._instanceGaps : null;
  const fcs = result && Array.isArray(result.fetchCallSites) ? result.fetchCallSites : null;
  const byProv = {};
  if (fcs) for (const f of fcs) byProv[f.provenance] = (byProv[f.provenance] || 0) + 1;
  const summary = {
    id: seed.id, url: seed.url, control: !!seed.control, artifacts: art, revision: stampOf(art).head,
    regime: stampOf(art).assertRegime, started: new Date(t0).toISOString(), wallS, backstopS, capMiB,
    roomAtStartMiB: room, waitedForRoomS: waitedS, load1AtStart: os.loadavg()[0],
    exit: { code, signal }, terminal,
    seed: (records.find((r) => r.name === '@SEED') || {}).body || null,
    /* Absent (null) when no `@RESULT` was printed, which is a different fact from an empty surface. */
    surface: result && !result.unparsable ? {
      fetchCallSites: fcs ? fcs.length : null, fetchCallSitesByProvenance: byProv,
      securitySinks: Array.isArray(result.securitySinks) ? result.securitySinks.length : null,
      securityRefires: Array.isArray(result.securityRefires) ? result.securityRefires.length : null,
      routedPosts: Array.isArray(result.routedPosts) ? result.routedPosts.length : null,
      flows: result._flows ?? null, unitsDone: result._unitsDone ?? null,
    } : null,
    resultPartials: partials, parkBytes,
    pageErrors: result && Array.isArray(result.pageErrors) ? result.pageErrors.map((m) => String(m).slice(0, 400)) : null,
    pageErrorsExplored: result && Array.isArray(result.pageErrorsExplored) ? result.pageErrorsExplored.map((m) => String(m).slice(0, 400)) : null,
    instanceGaps: gaps,
    records: counts, sends, paid, declined, logs,
    stderrLoose: loose.slice(-40), stdoutOther: otherStdout,
  };
  writeFileSync(join(outDir, seed.id + '.engine.json'), JSON.stringify(summary, null, 1));
  if (lastResult !== null) writeFileSync(join(outDir, seed.id + '.result.json.gz'), gzipSync(lastResult));
  writeFileSync(join(outDir, seed.id + '.records.jsonl.gz'),
                gzipSync(records.map((r) => JSON.stringify(r)).join('\n') + '\n' + loose.map((l) => JSON.stringify({ loose: l })).join('\n')));
  return summary;
}

/* The run's terminal event. A stop the census asked for is the backstop whatever the host printed after it,
   and an engine record names the construct that ended the run. */
function terminalOf({ code, signal, why, err, panic, stopAskedS, killedS, result }) {
  if (killedS !== null) return { kind: 'backstop-killed', at: `asked to stop at ${stopAskedS}s, killed at ${killedS}s` };
  if (why) return { kind: why.cond === 'unreachable' ? 'DFAIL' : (why.phase === 'assert' ? 'DCHECK' : 'WHY:' + why.phase),
                    file: fileOf(why.at), cond: why.cond, message: String(why.reason || ''), at: why.at };
  if (panic) return { kind: 'panic', file: panic.file, message: panic.message };
  if (err) return { kind: '@E', file: fileOf(err.at), cond: err.cond, message: String(err.reason || ''), at: err.at };
  if (stopAskedS !== null) return { kind: result ? 'backstop' : 'backstop-no-result', at: `asked to stop at ${stopAskedS}s` };
  if (signal) return { kind: 'signal', message: signal };
  if (code === 0 && result) return { kind: 'DONE' };
  return { kind: 'exit', message: `status ${code}${result ? '' : ', no @RESULT'}` };
}

/* ── table ── */
function crashKey(t) {
  if (!t.file) return null;
  return [t.kind, t.file, fold(t.cond || ''), fold(t.message)].join(' | ');
}

export function table(outDir) {
  const seeds = readdirSync(outDir).filter((f) => f.endsWith('.engine.json')).sort()
    .map((f) => JSON.parse(readFileSync(join(outDir, f), 'utf8')));
  const revisions = [...new Set(seeds.map((s) => s.revision))];
  const crashes = new Map(), gaps = new Map(), terminals = {};
  for (const s of seeds) {
    terminals[s.terminal.kind] = (terminals[s.terminal.kind] || 0) + 1;
    const k = crashKey(s.terminal);
    if (k) {
      if (!crashes.has(k)) crashes.set(k, { kind: s.terminal.kind, file: s.terminal.file, cond: s.terminal.cond || null,
                                            message: s.terminal.message, seeds: [] });
      crashes.get(k).seeds.push(s.id);
    }
    for (const g of s.instanceGaps || []) {
      const gk = g.siteFile + ' | ' + (g.composed ? fold(g.message) : g.message);
      if (!gaps.has(gk)) gaps.set(gk, { siteFile: g.siteFile, message: g.message, seeds: [], reached: 0 });
      const row = gaps.get(gk);
      row.seeds.push(s.id); row.reached += g.reached;
    }
  }
  const bySeeds = (a, b) => b.seeds.length - a.seeds.length || a.file?.localeCompare?.(b.file) || 0;
  const doc = {
    revisions, regimes: [...new Set(seeds.map((s) => s.regime))], seeds: seeds.length, terminals,
    crashes: [...crashes.values()].sort(bySeeds),
    gaps: [...gaps.values()].sort((a, b) => b.seeds.length - a.seeds.length || b.reached - a.reached),
    perSeed: seeds.map((s) => ({ id: s.id, terminal: s.terminal.kind, crash: crashKey(s.terminal), wallS: s.wallS,
                                 seedStatus: s.seed ? s.seed.status : null, sends: s.sends.length,
                                 declined: s.declined.length, surface: s.surface,
                                 pageErrors: s.pageErrors ? s.pageErrors.length : null,
                                 gaps: s.instanceGaps ? s.instanceGaps.length : null,
                                 load1AtStart: s.load1AtStart })),
  };
  writeFileSync(join(outDir, 'census.json'), JSON.stringify(doc, null, 1));
  const L = [];
  L.push(`# Real-site census at ${revisions.join(', ')} (${doc.regimes.join(', ')})`, '');
  L.push(`${seeds.length} seeds; terminal events: ${Object.entries(terminals).map(([k, n]) => `${k} ${n}`).join(', ')}.`, '');
  L.push('## Crash table (construct identity: kind | file | cond | message, digits folded)', '');
  L.push('| seeds | kind | file | cond | message | reached by |', '|---|---|---|---|---|---|');
  for (const c of doc.crashes)
    L.push(`| ${c.seeds.length} | ${c.kind} | ${c.file} | ${(c.cond || '').slice(0, 80)} | ${c.message.slice(0, 220).replace(/\|/g, '\\|')} | ${c.seeds.join(' ')} |`);
  L.push('', '## DFAIL sites crossed (`_instanceGaps`, release builds only)', '');
  if (!doc.gaps.length) L.push(doc.regimes.includes('release') ? 'None.' : 'Not stated: a dev build aborts at its first DFAIL, so its documents carry an empty list.');
  else {
    L.push('| seeds | reached | siteFile | message | reached by |', '|---|---|---|---|---|');
    for (const g of doc.gaps) L.push(`| ${g.seeds.length} | ${g.reached} | ${g.siteFile} | ${g.message.slice(0, 200)} | ${g.seeds.join(' ')} |`);
  }
  L.push('', '## Per seed', '', '| seed | terminal | wall s | seed status | sends | declined | fetch call sites | sinks | page errors | load1 |',
         '|---|---|---|---|---|---|---|---|---|---|');
  for (const p of doc.perSeed)
    L.push(`| ${p.id} | ${p.terminal} | ${p.wallS} | ${p.seedStatus ?? '-'} | ${p.sends} | ${p.declined} | ` +
           `${p.surface ? p.surface.fetchCallSites : '-'} | ${p.surface ? p.surface.securitySinks : '-'} | ${p.pageErrors ?? '-'} | ${p.load1AtStart.toFixed(1)} |`);
  writeFileSync(join(outDir, 'census.md'), L.join('\n') + '\n');
  return doc;
}

/* ── main ── */
const [cmd, ...rest] = process.argv.slice(2);
const flag = (name, dflt) => { const i = rest.indexOf(name); return i === -1 ? dflt : rest.splice(i, 2)[1]; };
if (cmd === 'build') {
  const [sha, artifactsRoot] = rest;
  if (!sha || !artifactsRoot) die('usage: census.mjs build <sha> <artifacts-root>');
  console.log(build(sha, artifactsRoot));
} else if (cmd === 'run') {
  const seedsFile = flag('--seeds', join(ROOT, 'testing', 'census', 'seeds.json'));
  const only = flag('--only', null);
  const backstopS = Number(flag('--backstop-s', '600'));
  const capMiB = Number(flag('--cap-mb', '3072'));
  const chromeLoads = Number(flag('--chrome-loads', '2'));
  const [art, outDir] = rest;
  if (!art || !outDir) die('usage: census.mjs run <artifacts-dir> <out-dir> [--seeds f] [--only a,b] [--backstop-s s] [--cap-mb m] [--chrome-loads n]');
  if (!stampOf(art)) die(`${art} holds no qjs.mjs.build.json`);
  const list = JSON.parse(readFileSync(seedsFile, 'utf8')).seeds
    .filter((s) => only === null || only.split(',').includes(s.id));
  mkdirSync(outDir, { recursive: true });
  for (const seed of list) {
    if (censusStop) break;
    /* The oracle's Chrome loads of the seed, in the hour of the engine's run of it. */
    if (chromeLoads > 0) {
      await waitForRoom(1500, seed.id + ' (Chrome)');
      const c = spawnSync('nice', ['-n', '19', 'timeout', String(chromeLoads * 240), process.execPath,
                                   join(ROOT, 'testing', 'census', 'chrome_observe.cjs'), join(outDir, 'chrome'),
                                   String(chromeLoads), seed.id, seed.url], { encoding: 'utf8' });
      console.log(`[census] ${seed.id}: Chrome exit ${c.status}: ${(c.stdout + c.stderr).trim().split('\n').slice(-chromeLoads).join(' / ')}`);
    }
    if (censusStop) break;
    const s = await runSeed(art, seed, outDir, backstopS, capMiB);
    console.log(`[census] ${s.id}: ${s.terminal.kind}${s.terminal.file ? ' ' + s.terminal.file + ': ' + s.terminal.message.slice(0, 160) : ''}` +
                ` (${s.wallS}s, ${s.sends.length} sends, ${s.surface ? s.surface.fetchCallSites : '-'} call sites)`);
    table(outDir);
  }
  if (chromeLoads > 0) {
    const o = spawnSync(process.execPath, [join(ROOT, 'testing', 'census', 'oracle.mjs'), outDir, join(outDir, 'chrome')], { encoding: 'utf8' });
    console.log(`[census] oracle exit ${o.status}: ${o.stdout}${o.stderr}`);
  }
} else if (cmd === 'table') {
  if (!rest[0]) die('usage: census.mjs table <out-dir>');
  table(rest[0]);
  console.log(readFileSync(join(rest[0], 'census.md'), 'utf8'));
} else die('usage: census.mjs (build <sha> <artifacts-root> | run <artifacts-dir> <out-dir> ... | table <out-dir>)');
