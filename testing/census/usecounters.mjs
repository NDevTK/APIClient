/* Chrome's use counters joined with the Web IDL audit's ABSENT members: for each member this engine does not
 * install, the share of Chrome page loads that reached it. Evidence beside the census, never in its place: the
 * census sees what crashes, and an absent member or a guard a page feature-detects crashes nothing.
 *   node testing/census/usecounters.mjs fetch <dir>          chromestatus's feature and CSS popularity, dated
 *   node testing/census/usecounters.mjs blink <dir>          Blink's IDL files at the followed Chromium's tag
 *   node testing/census/usecounters.mjs join <featurepopularity.json> [--fetched YYYY-MM-DD] [--blink <dir>]
 *                                            [--css <csspopularity.json>] [--top n] [--host <engine/host root>]
 *                                            [--json <out>]
 * A file's fetch date is its `.fetched.json` sidecar's (written by `fetch`), else `--fetched`, which the
 * fetcher states; the file itself carries only each counter's last reported day.
 * A member is joined to a counter two ways. Blink generates a [Measure] member's counter name:
 * V8<Interface>_<Member>_<AttributeGetter|AttributeSetter|Method> with the member's first letter upper-cased,
 * and V8<Interface>_Constructor. A [MeasureAs=<name>] member's counter is that name, read from Blink's IDL
 * (`--blink`, as `blink` fetched it), where several members can share one counter. Either way the member is
 * looked up on every interface of its inheritance chain and every mixin Blink's IDL includes into one. */

import { spawnSync } from 'node:child_process';
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import os from 'node:os';

import { cssProperties } from '../../engine/idl_installed.mjs';

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '..', '..');
const SOURCE = 'https://chromestatus.com/data/featurepopularity';
const CSS_SOURCE = 'https://chromestatus.com/data/csspopularity';
const die = (msg) => { console.error('[usecounters] ' + msg); process.exit(2); };
const curl = (args) => {
  const r = spawnSync('curl', ['-sSf', '--retry', '3', ...args], { stdio: 'inherit' });
  if (r.status !== 0) die(`curl ${args.join(' ')} exited ${r.status}`);
};

function fetchCounters(dir) {
  mkdirSync(dir, { recursive: true });
  for (const [file, source] of [['featurepopularity.json', SOURCE], ['csspopularity.json', CSS_SOURCE]]) {
    const out = join(dir, file);
    curl(['--max-time', '120', '-o', out, source]);
    const fetched = new Date().toISOString();
    writeFileSync(out + '.fetched.json', JSON.stringify({ source, fetched }) + '\n');
    console.log(`[usecounters] ${out} fetched ${fetched}`);
  }
}

/* A counters file's fetch date: its sidecar's, else the one the fetcher states. */
function fetchedOf(file, fetched) {
  const side = file + '.fetched.json';
  const at = existsSync(side) ? JSON.parse(readFileSync(side, 'utf8')).fetched : fetched;
  if (!at) die(`${file} has no ${side}; state its fetch date with --fetched YYYY-MM-DD`);
  return at;
}

/* Every .idl under third_party/blink/renderer at the followed Chromium's tag (engine/followed_chromium.json),
   from gitiles, into <dir>/idl/<path>, with <dir>/manifest.json naming the tag, the tree id and the count. */
function fetchBlink(dir) {
  const tag = JSON.parse(readFileSync(join(ROOT, 'engine', 'followed_chromium.json'), 'utf8')).fullVersion;
  const base = `https://chromium.googlesource.com/chromium/src/+/refs/tags/${tag}/third_party/blink/renderer/`;
  mkdirSync(dir, { recursive: true });
  curl(['--max-time', '300', '-o', join(dir, 'tree.json'), base + '?format=JSON&recursive=1']);
  /* Gitiles prefixes its JSON with `)]}'` and a newline, which is not JSON. */
  const tree = JSON.parse(readFileSync(join(dir, 'tree.json'), 'utf8').replace(/^\)\]\}'\n/, ''));
  const paths = tree.entries.filter((e) => e.type === 'blob' && e.name.endsWith('.idl')).map((e) => e.name);
  /* Gitiles answers 429 to a fast client, so the fetch is two at a time with long retries, and a rerun fetches
     only what an earlier one did not. */
  const want = paths.filter((p) => !existsSync(join(dir, 'b64', p)));
  const cfg = join(dir, 'curl.cfg');
  writeFileSync(cfg, want.map((p) => `url = "${base}${p}?format=TEXT"\noutput = "${join(dir, 'b64', p)}"`).join('\n') + '\n');
  if (want.length) curl(['--parallel', '--parallel-max', '2', '--create-dirs', '--max-time', '120',
                         '--retry', '10', '--retry-delay', '30', '-K', cfg]);
  for (const p of paths) {
    const out = join(dir, 'idl', p);
    mkdirSync(dirname(out), { recursive: true });
    writeFileSync(out, Buffer.from(readFileSync(join(dir, 'b64', p), 'utf8'), 'base64'));
  }
  rmSync(join(dir, 'b64'), { recursive: true, force: true });
  writeFileSync(join(dir, 'manifest.json'), JSON.stringify({ source: base, tag, tree: tree.id, files: paths,
                                                            fetched: new Date().toISOString() }, null, 1) + '\n');
  console.log(`[usecounters] ${paths.length} Blink IDL files at ${tag} (tree ${tree.id}) -> ${dir}/idl`);
}

/* Blink's [MeasureAs] counters by the (interface or mixin, member) they are written on, and its `A includes B`
   statements. A definition's body is split at its top-level semicolons; a member's identifier is the last
   identifier of an attribute, or the identifier an operation's argument list follows. */
function blinkMeasureAs(dir) {
  const manifest = JSON.parse(readFileSync(join(dir, 'manifest.json'), 'utf8'));
  const byMember = new Map(), includes = new Map();
  const add = (m, k, v) => { if (!m.has(k)) m.set(k, new Set()); m.get(k).add(v); };
  for (const p of manifest.files) {
    const src = readFileSync(join(dir, 'idl', p), 'utf8').replace(/\/\*[\s\S]*?\*\//g, '').replace(/\/\/.*$/gm, '');
    for (const m of src.matchAll(/(\w+)\s+includes\s+(\w+)\s*;/g)) add(includes, m[1], m[2]);
    const head = /(?:partial\s+)?(?:callback\s+)?interface\s+(?:mixin\s+)?(\w+)[^{;]*\{/g;
    for (let m; (m = head.exec(src));) {
      let depth = 1, at = head.lastIndex;
      for (; at < src.length && depth; at++) depth += src[at] === '{' ? 1 : src[at] === '}' ? -1 : 0;
      for (const raw of src.slice(head.lastIndex, at - 1).split(';')) {
        const ext = /^\s*\[([^\]]*)\]/.exec(raw);
        const as = ext && /\bMeasureAs\s*=\s*(\w+)/.exec(ext[1]);
        if (!as) continue;
        const rest = raw.slice(ext[0].length);
        /* Web IDL §2.5.6 Stringifiers: a bare `stringifier;` declares the `toString` operation. */
        const name = /^\s*stringifier\s*$/.test(rest) ? [null, 'toString']
                   : /\battribute\b/.test(rest.split('(')[0]) ? /(\w+)\s*$/.exec(rest) : /(\w+)\s*\(/.exec(rest);
        if (!name) die(`${p}: a [MeasureAs=${as[1]}] member whose identifier this reader cannot find: ${raw.trim()}`);
        add(byMember, `${m[1]}.${name[1]}`, as[1]);
      }
      head.lastIndex = at;
    }
  }
  return { manifest, byMember, includes };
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

/* CSSOM §2's supported CSS properties as css_style_declaration.c's property id space builds them: lexbor's
   registry (idl_installed.mjs reads the same rows the C indexes) followed by the engine's own, which
   cssd_own_init collects from five tables, and the legacy name aliases installed beside them. Each table is read out of the source that declares it, so a row
   added there is seen here; a table this reader cannot find stops the run. */
const OWN_CSS_TABLES = [
  { file: 'css/css_style_declaration.c', decl: 'CSSD_INITIAL_UNREGISTERED[]', rows: 'first' },
  { file: 'css/css_background_shorthand.c', decl: 'CSS_BACKGROUND_SHORTHAND_LONGHANDS[', rows: 'all' },
  { file: 'css/css_animation_shorthand.c', decl: 'CSS_ANIMATION_SHORTHAND_LONGHANDS[', rows: 'all' },
  { file: 'css/css_transition_shorthand.c', decl: 'CSS_TRANSITION_SHORTHAND_LONGHANDS[', rows: 'all' },
  { file: 'css/css_shorthand.c', decl: 'SHORTHANDS[]', rows: 'first' },
];
function engineCssProperties(host) {
  const reg = cssProperties();
  if (!reg.rows) die(`lexbor's property registry: ${reg.why}`);
  const names = new Set(reg.rows.map((r) => r.name));
  for (const t of OWN_CSS_TABLES) {
    const src = readFileSync(join(host, 'browser', 'core', t.file), 'utf8');
    const at = src.indexOf(t.decl);
    const end = src.indexOf('\n};', at);
    if (at < 0 || end < 0) die(`${t.file} no longer declares ${t.decl}, which cssd_own_init reads`);
    const body = src.slice(src.indexOf('{', at) + 1, end).replace(/\/\*[\s\S]*?\*\//g, '');
    const re = t.rows === 'all' ? /"([a-z-]+)"/g : /\{\s*"([a-z-]+)"/g;
    for (const m of body.matchAll(re)) names.add(m[1]);
  }
  /* The legacy name aliases a page can declare (css-cascade-5 §3.1), which CSSOM §2 counts as supported: lexbor's
     own alias rows (res.h's lxb_css_property_aliases), and Compat §3.4.1's rows css_style_declaration.c's
     cssd_host_alias_target honours, those whose unprefixed property is supported and not a registry row. */
  const lexborRes = readFileSync(join(host, '..', 'lexbor', 'source', 'lexbor', 'css', 'property', 'res.h'), 'utf8');
  const aliasAt = lexborRes.indexOf('lxb_css_property_aliases[');
  if (aliasAt < 0) die("lexbor's res.h no longer declares lxb_css_property_aliases, the alias rows CSSOM installs");
  const aliasBody = lexborRes.slice(aliasAt, lexborRes.indexOf('\n};', aliasAt));
  for (const m of aliasBody.matchAll(/\{\s*\(lxb_char_t\s*\*\)\s*"([a-z-]+)"/g)) names.add(m[1]);
  const registry = new Set(reg.rows.map((r) => r.name));
  const compat = readFileSync(join(host, 'browser', 'core', 'css', 'css_legacy_name_alias.c'), 'utf8');
  for (const m of compat.matchAll(/\{ "(-webkit-[a-z-]+)", "([a-z-]+)" \}/g))
    if (names.has(m[2]) && !registry.has(m[2])) names.add(m[1]);
  return names;
}

/* A chromestatus CSS counter's property name: it drops a vendor prefix's leading `-` (`webkit-appearance`) and
   names an alias `alias-<name>`, whose own leading `-` it drops the same way. `variable` counts custom
   properties, which CSSOM §2 excludes from the supported set, so it is not joined. */
function cssCounterProperty(n) {
  const bare = n.startsWith('alias-') ? n.slice(6) : n;
  return /^(webkit|moz|ms|o|epub|internal)-/.test(bare) ? '-' + bare : bare;
}

function join_(file, { fetched, top, host, jsonOut, blinkDir, cssFile }) {
  const fetchedAt = fetchedOf(file, fetched);
  const { rows, byName } = loadCounters(file);
  const newest = [...byName.values()].reduce((d, r) => (r.date > d ? r.date : d), '');
  const { audit, revision, dirty } = absentMembers(host);
  const blink = blinkDir ? blinkMeasureAs(blinkDir) : null;

  /* Each counter a member of `iface` can be counted under: [Measure]'s generated names on every interface of
     its chain, and [MeasureAs] names on those interfaces and the mixins Blink includes into them. */
  const countersOf = (chain, member) => {
    const out = [];
    for (const i of chain) {
      for (const k of ['AttributeGetter', 'AttributeSetter', 'Method'])
        out.push({ via: 'Measure', on: i, name: `V8${i}_${upperFirst(member)}_${k}` });
      if (!blink) continue;
      for (const owner of [i, ...(blink.includes.get(i) || [])])
        for (const name of blink.byMember.get(`${owner}.${member}`) || []) out.push({ via: 'MeasureAs', on: owner, name });
    }
    return out.filter((c) => byName.has(c.name));
  };

  const hits = new Map();
  let pairs = 0, matchedPairs = 0, ctors = 0, ctorHits = 0;
  const members = new Set(), matchedMembers = new Set();
  for (const { iface, chain, absent, ctorAbsent } of audit.interfaces) {
    if (chain[0] !== iface) die(`the audit's chain for ${iface} does not start at it: ${chain.join(' < ')}`);
    for (const m of absent) {
      pairs++; members.add(m);
      const found = countersOf(chain, m);
      if (!found.length) continue;
      matchedPairs++; matchedMembers.add(m);
      const best = found.reduce((a, b) => (byName.get(b.name).day_percentage > byName.get(a.name).day_percentage ? b : a));
      const key = `${best.on}.${m}`;
      if (!hits.has(key)) hits.set(key, { member: key, counter: best.name, via: best.via, pairs: 0, ...byName.get(best.name) });
      hits.get(key).pairs++;
    }
    if (ctorAbsent) {
      ctors++;
      const c = byName.get(`V8${iface}_Constructor`);
      if (c) { ctorHits++; hits.set(`${iface}.constructor`, { member: `${iface}.constructor`, counter: c.property_name,
                                                             via: 'Measure', pairs: 1, ...c }); }
    }
  }
  if (pairs !== audit.pairsAbsent)
    die(`the audit's rows hold ${pairs} interface-member pairs and its ledger states ${audit.pairsAbsent}`);
  const list = [...hits.values()].sort((a, b) => b.day_percentage - a.day_percentage || a.member.localeCompare(b.member));

  const pct = (x) => (100 * x).toFixed(x >= 0.001 ? 1 : 4) + '%';
  const L = [];
  L.push(`# Chrome use counters over this engine's ABSENT Web IDL members`, '');
  L.push(`- Counters: ${file}, from ${SOURCE}, fetched ${fetchedAt}; ${rows} rows, ${byName.size} names; ` +
         `newest reported day ${newest}. A row dated before it is a counter Chrome no longer reports, and its ` +
         `share is that day's.`);
  L.push(`- Members: engine/idlgen.mjs --json over ${audit.root} at ${revision}${dirty ? ' (with uncommitted changes)' : ''}: ` +
         `${audit.pairsAbsent} ABSENT interface-member pairs, ${audit.distinctAbsent} distinct members, ` +
         `${ctors} absent constructors; ${audit.unbuilt.length} interfaces declared unbuilt and ` +
         `${audit.unmapped.length} unmapped, whose members are not in the audit's rows. ABSENT is the audit's ` +
         `verdict over that root, so a member installed by a construct it cannot read is charged here too: ` +
         `grep a row's member in the tree before building it.`);
  L.push(blink ? `- [MeasureAs]: Blink's IDL at ${blink.manifest.tag} (tree ${blink.manifest.tree}, ${blink.manifest.files.length} ` +
                 `files, fetched ${blink.manifest.fetched}), ${blink.byMember.size} members carrying one.`
               : `- [MeasureAs]: not read (no --blink), so only [Measure]'s generated names are joined.`);
  L.push(`- Joined: ${matchedPairs} of ${pairs} pairs (${pct(pairs ? matchedPairs / pairs : 0)}), ${matchedMembers.size} of ` +
         `${members.size} distinct members, ${ctorHits} of ${ctors} constructors. The rest have no counter this join ` +
         `can name; their share is unknown, not zero. A [MeasureAs] counter several members share is their sum ` +
         `of use, not this member's alone.`, '');
  L.push('| share of page loads | member (where Blink counts it) | counter | via | pairs | day |', '|---|---|---|---|---|---|');
  for (const h of list.slice(0, top))
    L.push(`| ${pct(h.day_percentage)} | ${h.member} | ${h.counter} | ${h.via} | ${h.pairs} | ${h.date}${h.date < newest ? ' (retired)' : ''} |`);
  if (list.length > top) L.push('', `${list.length - top} more joined rows below ${pct(list[top - 1].day_percentage)}; --top raises the cut.`);
  const css = cssFile ? cssJoin(cssFile, fetched, host || join(ROOT, 'engine', 'host'), top, pct, L) : null;
  console.log(L.join('\n'));
  if (jsonOut) writeFileSync(jsonOut, JSON.stringify({ css, counters: { file, source: SOURCE, fetched: fetchedAt, rows, newest },
    members: { root: audit.root, revision, dirty, pairs, distinct: members.size, ctors },
    blink: blink && { tag: blink.manifest.tag, tree: blink.manifest.tree, files: blink.manifest.files.length },
    matched: { pairs: matchedPairs, distinct: matchedMembers.size, ctors: ctorHits }, hits: list }, null, 1) + '\n');
}

/* chromestatus's CSS property counters against the supported set: each counted property this engine does not
   support, by its share. Appends to `L`; returns the rows. */
function cssJoin(file, fetched, host, top, pct, L) {
  const fetchedAt = fetchedOf(file, fetched);
  const { rows, byName } = loadCounters(file);
  const newest = [...byName.values()].reduce((d, r) => (r.date > d ? r.date : d), '');
  const have = engineCssProperties(host);
  const counted = [...byName.values()].filter((r) => r.property_name !== 'variable');
  const absent = counted.filter((r) => !have.has(cssCounterProperty(r.property_name)))
    .sort((a, b) => b.day_percentage - a.day_percentage || a.property_name.localeCompare(b.property_name));
  L.push('', '# Chrome CSS property counters over this engine\'s unsupported properties', '');
  L.push(`- Counters: ${file}, from ${CSS_SOURCE}, fetched ${fetchedAt}; ${rows} rows, ${byName.size} names; ` +
         `newest reported day ${newest}; \`variable\` (custom properties) is not joined.`);
  L.push(`- Supported: CSSOM §2's set as css_style_declaration.c builds it under ${host}, ${have.size} properties. ` +
         `${absent.length} of ${counted.length} counted properties are not in it. A counter can also name an ` +
         `at-rule descriptor (\`src\`, \`font-display\`), which is no property: grep a row before building it.`, '');
  L.push('| share of page loads | property | counter | day |', '|---|---|---|---|');
  for (const r of absent.slice(0, top))
    L.push(`| ${pct(r.day_percentage)} | ${cssCounterProperty(r.property_name)} | ${r.property_name} | ${r.date}${r.date < newest ? ' (retired)' : ''} |`);
  if (absent.length > top) L.push('', `${absent.length - top} more below ${pct(absent[top - 1].day_percentage)}.`);
  return { file, fetched: fetchedAt, supported: have.size, counted: counted.length,
           absent: absent.map((r) => ({ property: cssCounterProperty(r.property_name), counter: r.property_name,
                                        share: r.day_percentage, date: r.date })) };
}

const [cmd, ...rest] = process.argv.slice(2);
const flag = (name) => { const i = rest.indexOf(name); return i === -1 ? null : rest.splice(i, 2)[1]; };
if (cmd === 'fetch') {
  if (!rest[0]) die('usage: usecounters.mjs fetch <dir>');
  fetchCounters(rest[0]);
} else if (cmd === 'blink') {
  if (!rest[0]) die('usage: usecounters.mjs blink <dir>');
  fetchBlink(resolve(rest[0]));
} else if (cmd === 'join') {
  const fetched = flag('--fetched'), top = Number(flag('--top') ?? 60), host = flag('--host'), jsonOut = flag('--json');
  const blinkDir = flag('--blink'), cssFile = flag('--css');
  if (!rest[0]) die('usage: usecounters.mjs join <featurepopularity.json> [--fetched YYYY-MM-DD] [--blink dir] [--css csspopularity.json] [--top n] [--host dir] [--json out]');
  join_(rest[0], { fetched, top, host: host && resolve(host), jsonOut, blinkDir: blinkDir && resolve(blinkDir),
                   cssFile: cssFile && resolve(cssFile) });
} else die('usage: usecounters.mjs (fetch <dir> | blink <dir> | join <featurepopularity.json> ...)');
