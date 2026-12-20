/* Chrome's use counters joined with the Web IDL audit's ABSENT members: for each member this engine does not
 * install, the share of Chrome page loads that reached it. Evidence beside the census, never in its place: the
 * census sees what crashes, and an absent member or a guard a page feature-detects crashes nothing.
 *   node testing/census/usecounters.mjs fetch <dir>          chromestatus's featurepopularity into <dir>, dated
 *   node testing/census/usecounters.mjs join <featurepopularity.json> [--fetched YYYY-MM-DD] [--top n]
 *                                            [--host <engine/host root>] [--json <out>]
 * A file's fetch date is its `.fetched.json` sidecar's (written by `fetch`), else `--fetched`, which the
 * fetcher states; the file itself carries only each counter's last reported day.
 * Only the names Blink generates for [Measure] are joined: V8<Interface>_<Member>_<AttributeGetter|
 * AttributeSetter|Method> with the member's first letter upper-cased, and V8<Interface>_Constructor. A counter
 * named by [MeasureAs=<name>] is not joined, which the matched share printed beside the table shows; joining
 * those needs the followed Chromium's IDL files, which carry each [MeasureAs] beside its member. */

import { spawnSync } from 'node:child_process';
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import os from 'node:os';

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '..', '..');
const SOURCE = 'https://chromestatus.com/data/featurepopularity';
const die = (msg) => { console.error('[usecounters] ' + msg); process.exit(2); };

function fetchCounters(dir) {
  mkdirSync(dir, { recursive: true });
  const out = join(dir, 'featurepopularity.json');
  const r = spawnSync('curl', ['-sSf', '--max-time', '120', '-o', out, SOURCE], { stdio: 'inherit' });
  if (r.status !== 0) die(`curl ${SOURCE} exited ${r.status}`);
  const fetched = new Date().toISOString();
  writeFileSync(out + '.fetched.json', JSON.stringify({ source: SOURCE, fetched }) + '\n');
  console.log(`[usecounters] ${out} fetched ${fetched}`);
}

/* The counters by name. A name chromestatus lists twice (a renumbered bucket) keeps its newest day's row. */
function loadCounters(file) {
  const rows = JSON.parse(readFileSync(file, 'utf8'));
  if (!Array.isArray(rows)) die(`${file} is not chromestatus's featurepopularity list`);
  const byName = new Map();
  for (const r of rows) {
    if (typeof r.property_name !== 'string' || typeof r.date !== 'string' || typeof r.day_percentage !== 'number')
      die(`${file} holds a row of another shape: ${JSON.stringify(r).slice(0, 200)}`);
    const had = byName.get(r.property_name);
    if (!had || r.date > had.date) byName.set(r.property_name, r);
  }
  return { rows: rows.length, byName };
}

/* The audit's ABSENT members, from engine/idlgen.mjs --json over `host` (the tree beside this file by default),
   with the revision and the state of the checkout it read. */
function absentMembers(host) {
  const tmp = mkdtempSync(join(os.tmpdir(), 'usecounters-'));
  const out = join(tmp, 'absent.json');
  const args = [join(ROOT, 'engine', 'idlgen.mjs'), '--json', out, ...(host ? ['--host', host] : [])];
  const r = spawnSync(process.execPath, args, { encoding: 'utf8', maxBuffer: 1 << 28 });
  if (!existsSync(out)) die(`engine/idlgen.mjs exited ${r.status} and wrote no ${out}: ${r.stderr.slice(-2000)}`);
  const audit = JSON.parse(readFileSync(out, 'utf8'));
  rmSync(tmp, { recursive: true, force: true });
  const tree = host || join(ROOT, 'engine', 'host');
  const git = (...a) => spawnSync('git', ['-C', tree, ...a], { encoding: 'utf8' }).stdout.trim();
  return { audit, revision: git('rev-parse', 'HEAD'), dirty: git('status', '--porcelain', '--', '.') !== '' };
}

const upperFirst = (s) => s.charAt(0).toUpperCase() + s.slice(1);

function join_(file, { fetched, top, host, jsonOut }) {
  const side = file + '.fetched.json';
  const fetchedAt = existsSync(side) ? JSON.parse(readFileSync(side, 'utf8')).fetched : fetched;
  if (!fetchedAt) die(`${file} has no ${side}; state its fetch date with --fetched YYYY-MM-DD`);
  const { rows, byName } = loadCounters(file);
  const newest = [...byName.values()].reduce((d, r) => (r.date > d ? r.date : d), '');
  const { audit, revision, dirty } = absentMembers(host);

  const hits = [];
  let pairs = 0, ctors = 0, ctorHits = 0;
  const members = new Set(), matchedMembers = new Set();
  for (const { iface, absent, ctorAbsent } of audit.interfaces) {
    for (const m of absent) {
      pairs++; members.add(m);
      const found = ['AttributeGetter', 'AttributeSetter', 'Method']
        .map((k) => byName.get(`V8${iface}_${upperFirst(m)}_${k}`)).filter(Boolean);
      if (!found.length) continue;
      const best = found.reduce((a, b) => (b.day_percentage > a.day_percentage ? b : a));
      matchedMembers.add(m);
      hits.push({ iface, member: m, counter: best.property_name, share: best.day_percentage, date: best.date });
    }
    if (ctorAbsent) {
      ctors++;
      const c = byName.get(`V8${iface}_Constructor`);
      if (c) { ctorHits++; hits.push({ iface, member: 'constructor', counter: c.property_name, share: c.day_percentage, date: c.date }); }
    }
  }
  if (pairs !== audit.pairsAbsent)
    die(`the audit's rows hold ${pairs} interface-member pairs and its ledger states ${audit.pairsAbsent}`);
  hits.sort((a, b) => b.share - a.share || a.iface.localeCompare(b.iface) || a.member.localeCompare(b.member));

  const pct = (x) => (100 * x).toFixed(x >= 0.001 ? 1 : 4) + '%';
  const L = [];
  L.push(`# Chrome use counters over this engine's ABSENT Web IDL members`, '');
  L.push(`- Counters: ${file}, from ${SOURCE}, fetched ${fetchedAt}; ${rows} rows, ${byName.size} names; ` +
         `newest reported day ${newest}. A row dated before it is a counter Chrome no longer reports, and its ` +
         `share is that day's.`);
  L.push(`- Members: engine/idlgen.mjs --json over ${audit.root} at ${revision}${dirty ? ' (with uncommitted changes)' : ''}: ` +
         `${audit.pairsAbsent} ABSENT interface-member pairs, ${audit.distinctAbsent} distinct members, ` +
         `${ctors} absent constructors; ${audit.unbuilt.length} interfaces declared unbuilt and ` +
         `${audit.unmapped.length} unmapped, whose members are not in the audit's rows.`);
  L.push(`- Joined by the names Blink generates for [Measure]: ${hits.length - ctorHits} of ${pairs} pairs ` +
         `(${pct(pairs ? (hits.length - ctorHits) / pairs : 0)}), ${matchedMembers.size} of ${members.size} ` +
         `distinct members, ${ctorHits} of ${ctors} constructors. The rest have no such counter or are counted ` +
         `under a [MeasureAs] name, which this join cannot read; their share is unknown, not zero.`, '');
  L.push('| share of page loads | interface.member | counter | day |', '|---|---|---|---|');
  for (const h of hits.slice(0, top))
    L.push(`| ${pct(h.share)} | ${h.iface}.${h.member} | ${h.counter} | ${h.date}${h.date < newest ? ' (retired)' : ''} |`);
  if (hits.length > top) L.push('', `${hits.length - top} more joined rows below ${pct(hits[top - 1].share)}; --top raises the cut.`);
  console.log(L.join('\n'));
  if (jsonOut) writeFileSync(jsonOut, JSON.stringify({ counters: { file, source: SOURCE, fetched: fetchedAt, rows, newest },
    members: { root: audit.root, revision, dirty, pairs, distinct: members.size, ctors },
    matched: { pairs: hits.length - ctorHits, distinct: matchedMembers.size, ctors: ctorHits }, hits }, null, 1) + '\n');
}

const [cmd, ...rest] = process.argv.slice(2);
const flag = (name) => { const i = rest.indexOf(name); return i === -1 ? null : rest.splice(i, 2)[1]; };
if (cmd === 'fetch') {
  if (!rest[0]) die('usage: usecounters.mjs fetch <dir>');
  fetchCounters(rest[0]);
} else if (cmd === 'join') {
  const fetched = flag('--fetched'), top = Number(flag('--top') ?? 60), host = flag('--host'), jsonOut = flag('--json');
  if (!rest[0]) die('usage: usecounters.mjs join <featurepopularity.json> [--fetched YYYY-MM-DD] [--top n] [--host dir] [--json out]');
  join_(rest[0], { fetched, top, host: host && resolve(host), jsonOut });
} else die('usage: usecounters.mjs (fetch <dir> | join <featurepopularity.json> ...)');
