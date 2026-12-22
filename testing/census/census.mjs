/* The standing real-site census (CLAUDE.md, Build and testing): the shipped host's run of each seed at one SHA,
 * one seed at a time under `nice -n 19`, and the crashes and DFAIL sites those runs reached, by construct.
 *   census.mjs build <sha> <artifacts-root> [--lane <name>]  freeze and build native-host, copy its artifacts out
 *                                              (or reuse); the lane picks the build slot (frozen_snapshot.sh)
 *   census.mjs run <artifacts-dir> <out-dir> [--seeds f] [--only a,b] [--backstop-s s] [--cap-mb m]
 *              [--chrome-loads n]                each seed's Chrome loads, its engine run, then the oracle
 *   census.mjs table <out-dir>                   the crash table again, from the per-seed summaries
 * Per seed `run` writes <id>.engine.json (the summary), <id>.result.json.gz (the surface: the host's whole
 * `@RESULT`, or where it printed none, its `@RESULTDELTA` partials folded) and
 * <id>.records.jsonl.gz (the stderr records); census.{md,json} is the table and chrome/ holds the oracle's
 * loads. A crash identity is the construct's file and message, never its line (terminalOf, crashKey); a DFAIL a
 * release build crossed is `_instanceGaps`'s siteFile and message. One run of a live site is not a
 * measurement: the table states which seeds reached a construct at this SHA, never a total to compare. */

import { spawn, spawnSync } from 'node:child_process';
import { existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync, copyFileSync } from 'node:fs';
import { gzipSync, gunzipSync } from 'node:zlib';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import os from 'node:os';

import { resultFold } from './result_delta.mjs';
import { trustAnchorArgs } from '../../engine/native_host.mjs';

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '..', '..');
/* The cgroup v1 memory controller's directory of this process, from /proc/self/cgroup's `memory` line; null where
   there is none. The path names the container, so it is read, never written down. */
function ownMemoryCgroup() {
  const line = readFileSync('/proc/self/cgroup', 'utf8').split('\n').find((l) => l.split(':')[1] === 'memory');
  return line ? join('/sys/fs/cgroup/memory', line.split(':')[2]) : null;
}
const CGROUP = process.env.CENSUS_CGROUP || ownMemoryCgroup();
const STORE = process.env.APICLIENT_OBJ_STORE || '/tmp/apiclient-frozen/objstore';
const GRACE_S = 300;

const die = (msg) => { console.error('[census] ' + msg); process.exit(2); };

/* A stop asked of the census (SIGTERM or SIGINT) is passed to the running seed's zone as its own stop request,
   that seed is recorded as `census-stopped`, and no later seed starts. */
let censusStop = false;
for (const sig of ['SIGTERM', 'SIGINT']) process.on(sig, () => { censusStop = true; });

/* MiB of room in the shared memory cgroup: its limit, less what it is charged, plus the page cache it could drop:
   the active file pages as well as the inactive, since a build leaves gigabytes of the former, but not those mapped
   by a running program or still to be written. Absent (null) where the cgroup files are not readable, which `run`
   refuses rather than guesses past. */
export function roomMiB(cg = CGROUP) {
  try {
    const bytes = (f) => Number(readFileSync(join(cg, f), 'utf8'));
    const stat = readFileSync(join(cg, 'memory.stat'), 'utf8');
    const of = (k) => Number(new RegExp(`^total_${k} (\\d+)$`, 'm').exec(stat)[1]);
    const cache = of('inactive_file') + of('active_file') - of('mapped_file') - of('dirty');
    return Math.floor((bytes('memory.limit_in_bytes') - bytes('memory.usage_in_bytes') + Math.max(0, cache)) / 1048576);
  } catch { return null; }
}

/* A construct's identity: its file without the line, and its message with digit runs folded. */
export const fold = (s) => String(s).replace(/0x[0-9a-f]+/gi, '0x#').replace(/[0-9]+/g, '#');
const fileOf = (at) => String(at).replace(/:\d+(:\d+)?$/, '');

/* A child stream's lines, each handed to `onLine(head, buf, bytes)` with its first 16 bytes, its bytes when it
   fits in `cap` (else null) and its length, so a line is never held past `cap`: a host's `@RESULT` and `@PARK`
   lines can outgrow the longest string V8 holds. `cap` is a number or a function of the line's first 16 bytes. */
function splitLines(stream, capOf, onLine) {
  let parts = [], bytes = 0, head = Buffer.alloc(0), over = false;
  const end = () => {
    onLine(head.toString('latin1'), over ? null : Buffer.concat(parts), bytes);
    parts = []; bytes = 0; head = Buffer.alloc(0); over = false;
  };
  stream.on('data', (chunk) => {
    for (let at = 0; ;) {
      const nl = chunk.indexOf(10, at);
      const piece = chunk.subarray(at, nl === -1 ? chunk.length : nl);
      if (head.length < 16) head = Buffer.concat([head, piece.subarray(0, 16 - head.length)]);
      bytes += piece.length;
      const cap = typeof capOf === 'function' ? capOf(head.toString('latin1')) : capOf;
      if (!over && bytes > cap) { over = true; parts = []; }
      if (!over) parts.push(Buffer.from(piece));
      if (nl === -1) break;
      end(); at = nl + 1;
    }
  });
  stream.on('end', () => { if (bytes > 0) end(); });
}
const RESULT_CAP = 128 * 1048576, STDERR_LINE_CAP = 4 * 1048576;
/* The zone prints each instance of the person's world's result document on stderr (session.rs's finish), which is
   as long as a `@RESULT`. */
const OBSERVED_HEAD = '[host] @OBSERVED';
const stderrCap = (head) => head === OBSERVED_HEAD ? RESULT_CAP : STDERR_LINE_CAP;

/* `[host] @OBSERVEDRESULT <head> <document>`, the person's world's instance and its result document, as
   {head, doc}; null for a line of another shape. The head is the zone's compact JSON, so the first `} ` at which
   the prefix parses ends it. */
function observedResultOf(line) {
  const m = /^\[host\] @OBSERVEDRESULT (\{.*)$/s.exec(line);
  if (!m) return null;
  for (let at = m[1].indexOf('} '); at !== -1; at = m[1].indexOf('} ', at + 1)) {
    let head;
    try { head = JSON.parse(m[1].slice(0, at + 1)); } catch { continue; }
    try { return { head, doc: JSON.parse(m[1].slice(at + 2)) }; } catch (e) { return { head, doc: null, unparsable: e.message }; }
  }
  return null;
}

/* One stderr line as {name, body} when it is a record (`@NAME {json}`, the zone's `[host] ` prefix removed).
   engine/qjs's DCHECK and DFAIL share one plain record, `@WHY <reason> (<file>:<line>)` (quickjs-check.h),
   which is read with no `cond`, since the line does not say which of the two it was. */
function recordOf(line) {
  const q = /^@WHY (.*) \(([^()\s]+:\d+)\)$/.exec(line);
  if (q) return { name: '@WHY', body: { phase: 'assert', cond: null, at: q[2], reason: q[1] } };
  const m = /^(?:\[host\] )?(@[A-Z][A-Z0-9_]*) (\{.*)$/.exec(line);
  if (!m) return null;
  try { return { name: m[1], body: JSON.parse(m[2]) }; } catch { return { name: m[1], body: null, raw: m[2].slice(0, 2000) }; }
}

/* ── build ── */
function stampOf(dir) {
  const f = join(dir, 'qjs.mjs.build.json');
  return existsSync(f) ? JSON.parse(readFileSync(f, 'utf8')) : null;
}

function build(sha, artifactsRoot, lane) {
  const full = spawnSync('git', ['-C', ROOT, 'rev-parse', '--verify', sha + '^{commit}'], { encoding: 'utf8' });
  if (full.status !== 0) die(`${sha} is not a commit here: ${full.stderr}`);
  const head = full.stdout.trim();
  const out = join(artifactsRoot, 'census-' + head.slice(0, 8));
  /* A census is a release build: a dev build aborts each seed at the first unbuilt construct its page reaches
     (a stylesheet declaring a property Chrome ships and this engine has not built is most pages), while a release
     run records every crossed DFAIL site in the seed's gap list and continues, which is what the census reports. */
  const have = stampOf(out);
  if (have && have.head === head && have.assertRegime !== 'release')
    die(`${out} holds a ${have.assertRegime} build of ${head}; a census reads a release build — remove it or name another root`);
  if (have && have.head === head && ['apiclient-host', 'apiclient-net-process', 'qjs.cwasm', 'qjs.wasm'].every((f) => existsSync(join(out, f)))) {
    console.log(`[census] reusing ${out} (${have.assertRegime})`);
    return out;
  }
  const r = spawnSync(join(ROOT, 'engine', 'frozen_snapshot.sh'),
                      [head, lane, 'prlimit', '--data=6442450944:', 'node', 'engine/build.mjs', 'native-host', 'release'],
                      { cwd: ROOT, stdio: 'inherit',
                        env: { ...process.env, APICLIENT_OBJ_STORE: STORE } });
  const snap = join(process.env.FROZEN_SNAPSHOT_ROOT || '/tmp/apiclient-frozen', `snap-${lane}-${head.slice(0, 8)}`);
  const files = { 'apiclient-host': 'engine/host/out/apiclient-host', 'apiclient-net-process': 'engine/host/out/apiclient-net-process',
                  'qjs.cwasm': 'engine/host/out/abi/qjs.cwasm', 'qjs.wasm': 'engine/host/out/abi/qjs.wasm', 'qjs.mjs.build.json': 'engine/host/out/abi/qjs.mjs.build.json' };
  const missing = Object.values(files).filter((f) => !existsSync(join(snap, f)));
  if (missing.length) die(`the build of ${head} (exit ${r.status}) left no ${missing.join(', ')} in ${snap}`);
  mkdirSync(out, { recursive: true });
  for (const [to, from] of Object.entries(files)) copyFileSync(join(snap, from), join(out, to));
  const stamp = stampOf(out);
  if (stamp.head !== head) die(`${out}'s stamp names ${stamp.head}, not ${head}`);
  if (stamp.assertRegime !== 'release') die(`the build of ${head} stamped ${stamp.assertRegime}, not release`);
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

/* What a partial's surface held, by the engine work retired when it was read, so two runs compare at equal work and not at
   the stop, which depends on the box: the addresses loaded as scripts (and those a drive asked for), and the calls. */
const SCRIPT_DOORS = new Set(['document-script', 'injected-script', 'module-import', 'script-element']);
function growthOf(doc, atS) {
  const rows = doc.fetchCallSites ?? [];
  const count = (p) => new Set(rows.filter(p).map((c) => `${c.method} ${c.url}`)).size;
  return { atS, work: doc._workRetired ?? null, scripts: count((c) => SCRIPT_DOORS.has(c.door)),
           drivenScripts: count((c) => SCRIPT_DOORS.has(c.door) && c.driven), calls: count((c) => c.kind === 'call') };
}

/* One seed's engine run, started once the cgroup's room exceeds the cap plus 500 MiB, under a soft
   `prlimit --data` of the cap. At the wall backstop the zone is asked to stop (SIGTERM, its own park-and-print
   path) and GRACE_S later its process group is killed; each is its own terminal event, never DONE. The backstop
   counts from the seed's document (`@SEED`): the host's first run of an engine compiles its module, tens of seconds of
   CPU before any engine runs, so a clock from the spawn would measure the compiler (`seedS` states what came before).
   A host that states no seed within SEED_S is stopped by that. */
const SEED_S = 600;
/* The compiled module the host was built with, or, beside a host built alone, the engine module it compiles itself. */
function engineArgs(art) {
  const compiled = join(art, 'qjs.cwasm');
  return existsSync(compiled) ? ['--engine', compiled] : ['--engine', join(art, 'qjs.wasm'), '--store', STORE];
}
async function runSeed(art, seed, outDir, backstopS, capMiB) {
  const { room, waitedS } = await waitForRoom(capMiB + 500, seed.id);
  /* The host's profile, fresh for each seed, so no seed's run starts from another's product. */
  const userData = mkdtempSync(join(os.tmpdir(), `census-${seed.id}-`));
  const args = ['-n', '19', 'prlimit', `--data=${capMiB * 1048576}:`, join(art, 'apiclient-host'),
                ...engineArgs(art), '--user-data-dir', userData,
                '--net-process', join(art, 'apiclient-net-process'), ...trustAnchorArgs(), '--seed', seed.url];
  const t0 = Date.now();
  let seedS = null;
  const child = spawn('nice', args, { detached: true, stdio: ['ignore', 'pipe', 'pipe'] });
  let lastResult = null, partials = 0, deltaBytes = 0, parkBytes = 0, otherStdout = 0;
  const fold = resultFold();
  let foldLost = null;
  const records = [], counts = {}, loose = [], growth = [];
  const sends = [], paid = [], declined = [], logs = [], observedResults = [];
  let why = null, err = null, panic = null;
  let resultBytes = 0, resultsOverCap = 0, lastPrintedKept = false;
  splitLines(child.stdout, RESULT_CAP, (head, buf, bytes) => {
    if (head.startsWith('@RESULTDELTA ')) {
      partials++; deltaBytes += bytes;
      if (foldLost !== null) return;
      if (!buf) { foldLost = `a delta of ${bytes} bytes, over the ${RESULT_CAP}-byte cap`; return; }
      try { fold.apply(buf.subarray(13).toString('utf8')); } catch (e) { foldLost = String(e.message); return; }
      growth.push(growthOf(fold.document(), Math.round((Date.now() - t0) / 100) / 10));
    } else if (head.startsWith('@RESULT ')) {
      resultBytes = bytes;
      lastPrintedKept = buf !== null;
      if (buf) lastResult = buf.subarray(8).toString('utf8'); else resultsOverCap++;
    } else if (head.startsWith('@PARK ')) parkBytes += bytes;
    else otherStdout++;
  });
  let panicNext = false, stderrOverCap = 0;
  splitLines(child.stderr, stderrCap, (head, buf) => {
    if (!buf) { stderrOverCap++; return; }
    const l = buf.toString('utf8');
    /* The person's world's result: its observed facts are kept whole (observedOf), its record slim. */
    const o = observedResultOf(l);
    if (o) {
      counts['@OBSERVEDRESULT'] = (counts['@OBSERVEDRESULT'] || 0) + 1;
      records.push({ name: '@OBSERVEDRESULT', body: { head: o.head, unparsable: o.unparsable ?? null } });
      observedResults.push(observedOf(o));
      return;
    }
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
    if (r.name === '@SEED' && seedS === null) seedS = (Date.now() - t0) / 1000;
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
  let stopAskedS = null, killedS = null, stoppedByCensus = false;   /* seconds since the spawn */
  const timer = setInterval(() => {
    const s = (Date.now() - t0) / 1000;
    /* The stop request goes to the zone alone (nice and prlimit exec it, so it holds the child's pid): the
       engine process must keep running for the zone to park it and print the result. */
    if (stopAskedS === null && (s >= (seedS === null ? SEED_S : seedS + backstopS) || censusStop)) {
      stopAskedS = Math.round(s); stoppedByCensus = censusStop;
      try { process.kill(child.pid, 'SIGTERM'); } catch { /* ended */ }
    }
    else if (stopAskedS !== null && killedS === null && s >= stopAskedS + GRACE_S) {
      killedS = Math.round(s); try { process.kill(-child.pid, 'SIGKILL'); } catch { /* ended */ }
    }
  }, 1000);
  const [code, signal] = await new Promise((ok) => child.on('close', (c, sg) => ok([c, sg])));
  rmSync(userData, { recursive: true, force: true });
  clearInterval(timer);
  const wallS = Math.round((Date.now() - t0) / 1000);

  /* No whole document (the root went, or the host was killed): the surface its partials stated. */
  const resultFrom = lastResult !== null ? 'whole' : partials && foldLost === null ? 'deltas' : null;
  if (resultFrom === 'deltas') lastResult = JSON.stringify(fold.document());
  /* What the run printed is kept before anything reads it, so a reader that fails loses no visit to the site. */
  if (lastResult !== null) writeFileSync(join(outDir, seed.id + '.result.json.gz'), gzipSync(lastResult));
  writeFileSync(join(outDir, seed.id + '.records.jsonl.gz'),
                gzipSync(records.map((r) => JSON.stringify(r)).join('\n') + '\n' + loose.map((l) => JSON.stringify({ loose: l })).join('\n')));
  let result = null;
  if (lastResult !== null) { try { result = JSON.parse(lastResult); } catch (e) { result = { unparsable: String(e.message) }; } }
  const terminal = stoppedByCensus ? { kind: 'census-stopped', at: `asked to stop at ${stopAskedS}s` }
                 : terminalOf({ code, signal, why, err, panic, stopAskedS, killedS, result,
                                parks: records.filter((r) => r.name === '@PARKING' || r.name === '@PARKED') });
  const gaps = result && Array.isArray(result._instanceGaps) ? result._instanceGaps : null;
  const fcs = result && Array.isArray(result.fetchCallSites) ? result.fetchCallSites : null;
  const byProv = {}, byKind = {};
  /* What the person's page itself sent, each shape of a request once (host/src/session.rs's fold_passive). A page that
     loaded states its own document at least, so none at all is a run or a build that stated nothing, never no API. */
  const observedRequests = records.filter((r) => r.name === '@OBSERVED').map((r) => r.body);
  if (fcs) for (const f of fcs) {
    byProv[f.provenance] = (byProv[f.provenance] || 0) + 1;
    byKind[f.kind ?? 'unstated'] = (byKind[f.kind ?? 'unstated'] || 0) + 1;
  }
  const summary = {
    id: seed.id, url: seed.url, control: !!seed.control, artifacts: art, revision: stampOf(art).head,
    regime: stampOf(art).assertRegime, started: new Date(t0).toISOString(), wallS, seedS, backstopS, capMiB,
    roomAtStartMiB: room, waitedForRoomS: waitedS, load1AtStart: os.loadavg()[0],
    exit: { code, signal }, stop: { askedS: stopAskedS, killedS, byCensus: stoppedByCensus }, terminal,
    seed: (records.find((r) => r.name === '@SEED') || {}).body || null,
    /* Absent (null) when no `@RESULT` was printed, which is a different fact from an empty surface. */
    surface: result && !result.unparsable ? {
      fetchCallSites: fcs ? fcs.length : null, fetchCallSitesByProvenance: byProv, fetchCallSitesByKind: byKind,
      securitySinks: Array.isArray(result.securitySinks) ? result.securitySinks.length : null,
      securityRefires: Array.isArray(result.securityRefires) ? result.securityRefires.length : null,
      routedPosts: Array.isArray(result.routedPosts) ? result.routedPosts.length : null,
      flows: result._flows ?? null, unitsDone: result._unitsDone ?? null,
    } : null,
    /* The surface above is the whole `@RESULT` when it fit RESULT_CAP (`resultFrom` 'whole'), else the folded
       `@RESULTDELTA` partials ('deltas'), which `foldLost` says could not be folded. */
    resultFrom, resultPartials: partials, deltaBytes, foldLost, resultBytes, resultsOverCap, lastPrintedKept,
    parkBytes, stderrOverCap, growth,
    /* Each instance whose frontier was written down: what it rested on, and what was written once it was. */
    parks: records.filter((r) => r.name === '@PARKING').map((r) => ({ ...r.body,
      ...records.find((q) => q.name === '@PARKED' && q.body.instance === r.body.instance)?.body })),
    /* The widest step of each kind (engine.h's engine_step_widest_json); null where no whole result was printed. */
    stepWidest: result && result._cold ? result._cold.stepWidest ?? null : null,
    pageErrors: result && Array.isArray(result.pageErrors) ? result.pageErrors.map((m) => String(m).slice(0, 400)) : null,
    pageErrorsExplored: result && Array.isArray(result.pageErrorsExplored) ? result.pageErrorsExplored.map((m) => String(m).slice(0, 400)) : null,
    instanceGaps: gaps,
    /* The person's world (the observed world the oracle compares): the first instance of it whose result states
       its top-level document's facts, null when none did; `observedResults` counts every instance's. */
    pageApi: observedRequests.length ? pageApiOf(observedRequests) : null,
    observed: observedResults.find((o) => o.world !== null) || null, observedResults: observedResults.length,
    records: counts, sends, paid, declined, logs,
    stderrLoose: loose.slice(-40), stdoutOther: otherStdout,
  };
  writeFileSync(join(outDir, seed.id + '.engine.json'), JSON.stringify(summary, null, 1));
  return summary;
}

/* What the oracle reads of one instance of the person's world: its head, its page errors and its `observedWorld`
   (solver/observed_world.h), which is null in an instance whose root is no top-level traversable's and absent
   (undefined, kept as null with `worldAbsent`) in a build that predates it. */
function observedOf({ head, doc, unparsable }) {
  if (!doc) return { head, unparsable: unparsable ?? null, pageErrors: null, world: null, worldAbsent: true };
  return { head, pageErrors: Array.isArray(doc.pageErrors) ? doc.pageErrors.map((m) => String(m).slice(0, 400)) : null,
           world: doc.observedWorld ?? null, worldAbsent: !('observedWorld' in doc) };
}

/* The endpoints of the page's own API calls (an address a redirect chose is the server's), with how many addresses its
   other requests went to. */
function pageApiOf(requests) {
  const at = (r) => `${r.method} ${r.origin}/${r.template.join('/')}${r.operation ? ` ${r.operation}` : ''}`;
  const kinds = (k) => new Set(requests.filter((r) => r.kind === k && !r.redirected).map(at));
  const calls = kinds('call');
  return { endpoints: calls.size, calls: [...calls], pages: kinds('page').size, assets: kinds('asset').size };
}

/* The run's terminal event. A stop the census asked for is the backstop whatever the host printed after it,
   and an engine record names the construct that ended the run. */
function terminalOf({ code, signal, why, err, panic, stopAskedS, killedS, result, parks = [] }) {
  /* A park's `@PARKING` with no `@PARKED` after it: the write its engine was inside. */
  const written = new Set(parks.filter((p) => p.name === '@PARKED').map((p) => p.body.instance));
  const open = parks.filter((p) => p.name === '@PARKING' && !written.has(p.body.instance));
  const unended = open.length ? `, inside the park of ${open.map((p) =>
    `${p.body.person ? 'the person\'s' : 'solving'} instance ${p.body.instance}`).join(', ')}` : '';
  if (killedS !== null) return { kind: 'backstop-killed', at: `asked to stop at ${stopAskedS}s, killed at ${killedS}s${unended}` };
  if (why) return { kind: why.cond === null ? 'DCHECK/DFAIL' : why.cond === 'unreachable' ? 'DFAIL'
                         : why.phase === 'assert' ? 'DCHECK' : 'WHY:' + why.phase,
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

/* A seed's terminal event re-derived from its kept stderr records, so a reader of the records that improves
   lands in every table without a re-run. The stop facts are the summary's. */
function rederive(outDir, s) {
  const f = join(outDir, s.id + '.records.jsonl.gz');
  /* A summary written before `stop` was kept states its stop only in its terminal's text. */
  const asked = /asked to stop at (\d+)s(?:, killed at (\d+)s)?/.exec(s.terminal.at || '');
  const stop = s.stop || { askedS: asked ? Number(asked[1]) : null, killedS: asked && asked[2] ? Number(asked[2]) : null,
                           byCensus: s.terminal.kind === 'census-stopped' };
  if (!existsSync(f) || stop.byCensus) return s;
  let why = null, err = null, panic = null, panicNext = false;
  const parks = [];
  for (const line of gunzipSync(readFileSync(f)).toString('utf8').split('\n').filter(Boolean)) {
    const o = JSON.parse(line);
    const r = o.loose !== undefined ? recordOf(o.loose) : o;
    if (r === null) {
      const p = /panicked at (.+?):\d+:\d+:?(.*)$/.exec(o.loose);
      if (p && !panic) { panic = { file: p[1], message: p[2].trim() }; panicNext = !panic.message; }
      else if (panicNext) { panic.message = o.loose.trim(); panicNext = false; }
      continue;
    }
    if (r.name === '@WHY' && !why) why = r.body;
    else if (r.name === '@E' && !err) err = r.body;
    else if (r.name === '@PARKING' || r.name === '@PARKED') parks.push(r);
  }
  const result = existsSync(join(outDir, s.id + '.result.json.gz'));
  return { ...s, terminal: terminalOf({ code: s.exit.code, signal: s.exit.signal, why, err, panic,
                                        stopAskedS: stop.askedS, killedS: stop.killedS, result, parks }) };
}

export function table(outDir) {
  const seeds = readdirSync(outDir).filter((f) => f.endsWith('.engine.json')).sort()
    .map((f) => rederive(outDir, JSON.parse(readFileSync(join(outDir, f), 'utf8'))));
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
      /* A DFAILF_DETAIL construct tallies its crossings by the input each named (solver/gap_report.h). */
      if (g.details !== undefined) {
        if (!Array.isArray(g.details) || !Number.isInteger(g.detailsUnkept))
          throw new Error(`seed ${s.id}: a gap row's details are not {details: [...], detailsUnkept}`);
        row.details ??= new Map(); row.detailsUnkept = (row.detailsUnkept ?? 0) + g.detailsUnkept;
        for (const d of g.details) {
          if (!row.details.has(d.detail)) row.details.set(d.detail, { detail: d.detail, seeds: [], reached: 0 });
          const dr = row.details.get(d.detail);
          dr.seeds.push(s.id); dr.reached += d.reached;
        }
      }
    }
  }
  const bySeeds = (a, b) => b.seeds.length - a.seeds.length || a.file?.localeCompare?.(b.file) || 0;
  const doc = {
    revisions, regimes: [...new Set(seeds.map((s) => s.regime))], seeds: seeds.length, terminals,
    crashes: [...crashes.values()].sort(bySeeds),
    gaps: [...gaps.values()].sort((a, b) => b.seeds.length - a.seeds.length || b.reached - a.reached)
      .map((g) => g.details ? { ...g, details: [...g.details.values()]
        .sort((a, b) => b.seeds.length - a.seeds.length || b.reached - a.reached || a.detail.localeCompare(b.detail)) } : g),
    perSeed: seeds.map((s) => ({ id: s.id, terminal: s.terminal.kind, crash: crashKey(s.terminal), wallS: s.wallS,
                                 seedStatus: s.seed ? s.seed.status : null, sends: s.sends.length,
                                 declined: s.declined.length, surface: s.surface, pageApi: s.pageApi ?? null,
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
  /* A DFAILF composes its message from what it met, so one site can stand in several rows above; this rollup
     reads them by file, which is a coarser question and is labelled as one. */
  const byFile = new Map();
  for (const c of doc.crashes) {
    if (!byFile.has(c.file)) byFile.set(c.file, { rows: 0, seeds: new Set() });
    byFile.get(c.file).rows++; c.seeds.forEach((x) => byFile.get(c.file).seeds.add(x));
  }
  L.push('', '### The same rows by file (a coarser question than identity)', '', '| seeds | rows | file |', '|---|---|---|');
  for (const [f, v] of [...byFile].sort((a, b) => b[1].seeds.size - a[1].seeds.size))
    L.push(`| ${v.seeds.size} | ${v.rows} | ${f} |`);
  L.push('', '## DFAIL sites crossed (`_instanceGaps`, release builds only)', '');
  if (!doc.gaps.length) L.push(doc.regimes.includes('release') ? 'None.' : 'Not stated: a dev build aborts at its first DFAIL, so its documents carry an empty list.');
  else {
    L.push('| seeds | reached | siteFile | message | reached by |', '|---|---|---|---|---|');
    for (const g of doc.gaps) L.push(`| ${g.seeds.length} | ${g.reached} | ${g.siteFile} | ${g.message.slice(0, 200)} | ${g.seeds.join(' ')} |`);
    for (const g of doc.gaps.filter((x) => x.details)) {
      L.push('', `### Inputs that reached ${g.siteFile}: ${g.message.slice(0, 120)}`, '',
             `${g.details.length} distinct; ${g.detailsUnkept} crossings had no room for their detail.`, '',
             '| seeds | reached | detail | reached by |', '|---|---|---|---|');
      for (const d of g.details) L.push(`| ${d.seeds.length} | ${d.reached} | ${d.detail.replace(/\|/g, '\\|')} | ${d.seeds.join(' ')} |`);
    }
  }
  L.push('', '## Per seed', '', '| seed | terminal | wall s | seed status | sends | declined | page API endpoints | fetch call sites | sinks | page errors | load1 |',
         '|---|---|---|---|---|---|---|---|---|---|---|');
  for (const p of doc.perSeed)
    L.push(`| ${p.id} | ${p.terminal} | ${p.wallS} | ${p.seedStatus ?? '-'} | ${p.sends} | ${p.declined} | ` +
           `${p.pageApi ? p.pageApi.endpoints : '-'} | ${p.surface ? p.surface.fetchCallSites : '-'} | ${p.surface ? p.surface.securitySinks : '-'} | ${p.pageErrors ?? '-'} | ${p.load1AtStart.toFixed(1)} |`);
  writeFileSync(join(outDir, 'census.md'), L.join('\n') + '\n');
  return doc;
}

/* ── main ── */
const [cmd, ...rest] = process.argv.slice(2);
const flag = (name, dflt) => { const i = rest.indexOf(name); return i === -1 ? dflt : rest.splice(i, 2)[1]; };
if (cmd === 'build') {
  const [sha, artifactsRoot] = rest;
  if (!sha || !artifactsRoot) die('usage: census.mjs build <sha> <artifacts-root> [--lane <name>]');
  console.log(build(sha, artifactsRoot, flag('--lane', 'census')));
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
                ` (${s.wallS}s, ${s.sends.length} sends, ${s.pageApi ? s.pageApi.endpoints : '-'} page API endpoints, ${s.surface ? s.surface.fetchCallSites : '-'} call sites)`);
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
