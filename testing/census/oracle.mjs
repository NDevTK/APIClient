/* The differential oracle's comparison: what the followed Chrome observed loading each seed (chrome_observe.cjs)
 * against the engine's observed world on the same seed (census.mjs's <id>.engine.json).
 *   node testing/census/oracle.mjs <census-out-dir> <chrome-dir>
 * writes <census-out-dir>/oracle.{json,md}. A Chrome load counts when its navigation answered a status, its
 * renderer did not crash and it ended at the engine's seed document; a status the engine's seed reply does not
 * share is a divergence, since a site that challenges one client and serves the other tells them apart. Live
 * pages vary between loads, so each kind compares identities, never bytes: a request is its method and
 * identity.cjs's identity, a page error its message with digit runs folded, a mutation chrome_observe.cjs's
 * kind, and a fact is STABLE when every counted Chrome load observed it and VARYING when only some did. A
 * divergence is stated against the stable set; Chrome's own variance is stated beside it, so an engine
 * difference inside what Chrome varies on reads as such.
 *
 * The engine's observed world is the unforced run: its requests are the zone's `@SEND`s (under the egress default
 * only the page's own unforced acts are sent; a forced world's request is `@DECLINED`), and its page errors, DOM
 * mutations and values read back are the person's world's own result (census.mjs's `observed`,
 * solver/observed_world.h). What the engine does not export for that world is reported as `unexported`, with what
 * Chrome saw, never as an agreement or a zero. */

import { existsSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { createRequire } from 'node:module';
const { describeUrl } = createRequire(import.meta.url)('../realsite/identity.cjs');

const [censusDir, chromeDir] = process.argv.slice(2);
if (!censusDir || !chromeDir) {
  console.error('usage: node testing/census/oracle.mjs <census-out-dir> <chrome-dir>');
  process.exit(2);
}
const fold = (s) => String(s).replace(/0x[0-9a-f]+/gi, '0x#').replace(/[0-9]+/g, '#').trim();
const reqKey = (method, url) => { const d = describeUrl(url); return d.origin === null ? null : method + ' ' + d.identity; };

/* Fetch §2.2.5 destinations as Chrome's resource types name them, for comparing a request's kind. */
const DEST_OF_TYPE = { document: 'document', script: 'script', stylesheet: 'style', image: 'image', font: 'font',
                       media: 'video|audio|track', manifest: 'manifest', fetch: 'empty', xhr: 'empty',
                       eventsource: 'empty', websocket: 'websocket', texttrack: 'track', ping: 'empty' };

function stableOf(sets) {
  const every = new Set([...sets[0]].filter((k) => sets.every((s) => s.has(k))));
  const some = new Set(sets.flatMap((s) => [...s]));
  return { stable: every, varying: new Set([...some].filter((k) => !every.has(k))), any: some };
}

/* The terminal event census.mjs's table re-derived from the kept records, where the table has been written. */
const tableFile = join(censusDir, 'census.json');
const tableTerminal = new Map(existsSync(tableFile) ? JSON.parse(readFileSync(tableFile, 'utf8')).perSeed.map((p) => [p.id, p.terminal]) : []);

function compareSeed(id) {
  const engine = JSON.parse(readFileSync(join(censusDir, id + '.engine.json'), 'utf8'));
  const dir = join(chromeDir, id);
  const all = existsSync(dir) ? readdirSync(dir).filter((f) => /^chrome-\d+\.json$/.test(f)).sort()
    .map((f) => JSON.parse(readFileSync(join(dir, f), 'utf8'))) : [];
  const answered = all.filter((l) => !l.crashed && l.nav && typeof l.nav.status === 'number');
  /* A server can answer identical fresh navigations with different documents (web.whatsapp.com sends a share
     to /login/), so a seed no load shares a document with states `navigation-url` and compares nothing else.
     chrome_observe.cjs writes `finalUrl` as identity.cjs's identity; with no seed reply every load counts. */
  const engDoc = engine.seed && engine.seed.url ? describeUrl(engine.seed.url).identity : null;
  const loads = engDoc === null ? answered : answered.filter((l) => l.nav.finalUrl === engDoc);
  const out = { id, engineTerminal: (tableTerminal.get(id) || engine.terminal.kind), engineRevision: engine.revision, chromeLoads: all.length,
                chromeCounted: loads.length, chrome: all[0] ? all[0].chrome : null, divergences: [],
                variance: { documents: [...new Set(answered.map((l) => l.nav.finalUrl))] } };
  const div = (kind, detail) => out.divergences.push({ kind, ...detail });
  if (answered.length && !loads.length) {
    div('navigation-url', { chrome: out.variance.documents, engine: engDoc });
    out.skipped = `no Chrome load ended at the engine's document ${engDoc} (Chrome's: ${out.variance.documents.join(', ')})`;
    return out;
  }
  if (!loads.length) { out.skipped = all.length ? 'no Chrome load answered a status' : 'no Chrome capture'; return out; }
  const statuses = [...new Set(loads.map((l) => l.nav.status))];
  out.variance.navigation = statuses;
  const engStatus = engine.seed ? engine.seed.status : null;
  if (statuses.length === 1 && engStatus !== statuses[0])
    div('navigation-status', { chrome: statuses[0], engine: engStatus, chromeTitle: loads[0].document.title || null });

  /* Requests. */
  const chromeSeqs = loads.map((l) => l.requests.map((r) => r.origin === null ? null : r.method + ' ' + r.identity).filter(Boolean));
  const R = stableOf(chromeSeqs.map((s) => new Set(s)));
  const chromeRow = (k) => { for (const l of loads) { const r = l.requests.find((x) => x.method + ' ' + x.identity === k); if (r) return r; } return null; };
  const engSeq = engine.sends.map((s) => reqKey(s.method, s.url)).filter(Boolean);
  const engSet = new Set(engSeq);
  const declinedText = engine.declined.map((d) => d.notice).join('\n');
  out.variance.requests = { stable: R.stable.size, varying: R.varying.size,
                            perLoad: chromeSeqs.map((s) => new Set(s).size) };
  const missing = [...new Set(chromeSeqs[0])].filter((k) => R.stable.has(k) && !engSet.has(k));
  for (const k of missing) {
    const r = chromeRow(k);
    div('request-missing', { request: k, chromeType: r.resourceType, initiator: r.initiator ? r.initiator.type : null,
                             chromeOrder: r.order, declinedByEgress: declinedText.includes(k.split(' ')[1].split('?')[0]) });
  }
  for (const k of [...engSet].filter((k) => !R.any.has(k))) {
    const s = engine.sends.find((x) => reqKey(x.method, x.url) === k);
    div('request-extra', { request: k, engineDest: s.dest, engineOrder: s.order });
  }
  for (const k of [...engSet].filter((k) => R.varying.has(k)))
    out.variance.engineSentVarying = (out.variance.engineSentVarying || 0) + 1;
  /* Order over what both sides requested: the first index at which the two sequences, each restricted to the
     shared stable identities and deduplicated, name different requests. */
  const shared = (seq) => [...new Set(seq)].filter((k) => R.stable.has(k) && engSet.has(k));
  const a = shared(chromeSeqs[0]), b = shared(engSeq);
  const at = a.findIndex((k, i) => b[i] !== k);
  if (at !== -1) div('request-order', { index: at, chrome: a[at], engine: b[at], shared: a.length });
  /* Chrome's own order stability over the same set, so an order divergence is read against it. */
  out.variance.orderStable = chromeSeqs.every((s) => shared(s).join('\n') === a.join('\n'));
  for (const k of a) {
    const r = chromeRow(k), s = engine.sends.find((x) => reqKey(x.method, x.url) === k);
    const want = DEST_OF_TYPE[r.resourceType];
    if (want && s.dest && !want.split('|').includes(s.dest))
      div('request-destination', { request: k, chromeType: r.resourceType, engineDest: s.dest });
  }

  /* Page errors: the person's world's own `pageErrors` where census.mjs kept its result, since that instance runs
     the observed world alone; else the solving root's `pageErrors` less `pageErrorsExplored`, a message reported on
     some path nothing forced (solver/result.h), short of its named residual for example-less forks. */
  const E = stableOf(loads.map((l) => new Set(l.errors.map((e) => fold(e.message)))));
  out.variance.pageErrors = { stable: E.stable.size, varying: E.varying.size };
  const personErrors = engine.observed ? engine.observed.pageErrors : null;
  if (personErrors === null && (engine.pageErrors === null || engine.pageErrorsExplored === null))
    div('page-errors-unexported', { chrome: [...E.stable] });
  else {
    const explored = new Set(personErrors === null ? engine.pageErrorsExplored : []);
    const engErr = new Set((personErrors ?? engine.pageErrors).filter((m) => !explored.has(m))
                             .map((m) => fold(String(m).replace(/^Uncaught /, ''))));
    out.pageErrorsFrom = personErrors === null ? 'solving root' : 'person';
    for (const m of E.stable) if (![...engErr].some((e) => e.includes(m) || m.includes(e))) div('page-error-missing', { message: m });
    for (const m of engErr) if (![...E.any].some((c) => c.includes(m) || m.includes(c))) div('page-error-extra', { message: m });
  }

  /* Console. Chrome's messages include the ones the browser writes itself (a failed resource load, a policy
     report), which no console.* call makes; they are counted apart and compared with nothing. */
  const own = (c) => !/^Failed to load resource|^Refused to |^Access to .* blocked by CORS|^\[Report Only\]|^Error with (Feature|Permissions)-Policy header/.test(c.text);
  const consoleKey = (level, text) => (level === 'warning' ? 'warn' : level) + ' ' + fold(text).slice(0, 160);
  const C = stableOf(loads.map((l) => new Set(l.console.filter(own).map((c) => consoleKey(c.type, c.text)))));
  out.variance.console = { stable: C.stable.size, varying: C.varying.size,
                           browserWritten: loads.map((l) => l.console.filter((c) => !own(c)).length) };
  const logs = engine.logs || null;
  if (logs !== null && !logs.some((g) => g.provenance === null)) {
    const observedLogs = logs.filter((g) => g.provenance !== 'forced' && g.pinned !== 'pinned');
    out.engineConsole = { observed: observedLogs.length, forced: logs.length - observedLogs.length };
    const eng = new Set(observedLogs.map((g) => consoleKey(g.level, g.text)));
    for (const k of C.stable) if (!eng.has(k)) div('console-missing', { message: k });
    for (const k of eng) if (!C.any.has(k)) div('console-extra', { message: k });
  }
  /* DOM mutations: the main frame's MutationObserver log against the person's world's (solver/observed_world.h),
     both keyed by chrome_observe.cjs's kind (type, target name, attribute). A kind is compared against the stable
     set; a stable kind's count against the range Chrome's loads span; the record order up to the prefix Chrome's
     own loads agree on, since a divergence past it is inside Chrome's variance. */
  const muts = loads.map((l) => l.document && l.document.mutations ? l.document.mutations : null);
  const M = stableOf(muts.map((m) => new Set(m ? Object.keys(m.counts) : [])));
  const recKey = (r) => [r.type, r.target, r.attribute ?? '', r.added.join(','), r.removed.join(',')].join(' | ');
  const heads = muts.filter(Boolean).map((m) => m.head.map(recKey));
  const agreed = heads.length ? heads[0].findIndex((k, i) => heads.some((h) => h[i] !== k)) : -1;
  out.variance.mutations = { totals: muts.map((m) => m ? m.total : null), stableKinds: M.stable.size, varyingKinds: M.varying.size,
                             headAgreed: agreed === -1 ? (heads[0] ? heads[0].length : 0) : agreed };
  const vals = loads.map((l) => l.document || {});
  const sameAcross = (f) => vals.every((v) => JSON.stringify(f(v)) === JSON.stringify(f(vals[0])));
  out.variance.values = { title: sameAcross((v) => v.title), location: sameAcross((v) => v.location),
                          readyState: sameAcross((v) => v.readyState), elements: vals.map((v) => v.elements),
                          cookieNames: sameAcross((v) => v.cookieNames) };
  if (logs === null || logs.some((g) => g.provenance === null))
    div('console-unexported', { chromeStable: C.stable.size, first: [...C.stable].slice(0, 3) });
  const world = engine.observed ? engine.observed.world : null;
  out.engineObserved = engine.observed ? { instance: engine.observed.head.instance, url: engine.observed.head.url,
                                           ended: engine.observed.head.ended, valuesAt: world ? world.valuesAt : null }
                                       : null;
  if (!world) {
    div('mutations-unexported', { chromeStableKinds: M.stable.size, chromeTotals: out.variance.mutations.totals });
    div('values-unexported', { title: vals[0].title, location: vals[0].location, cookieNames: vals[0].cookieNames });
    return out;
  }
  const em = world.mutations;
  out.engineMutations = { total: em.total, kinds: Object.keys(em.counts).length, head: em.head.length };
  for (const k of [...M.stable].sort()) {
    const counts = muts.filter(Boolean).map((m) => m.counts[k]);
    const lo = Math.min(...counts), hi = Math.max(...counts);
    if (!(k in em.counts)) div('mutation-kind-missing', { kind: k, chrome: lo === hi ? lo : [lo, hi] });
    else if (em.counts[k] < lo || em.counts[k] > hi) div('mutation-count', { kind: k, chrome: lo === hi ? lo : [lo, hi], engine: em.counts[k] });
  }
  for (const k of Object.keys(em.counts).sort())
    if (!M.any.has(k)) div('mutation-kind-extra', { kind: k, engine: em.counts[k] });
  if (heads.length) {
    const eng = em.head.map(recKey), upTo = Math.min(out.variance.mutations.headAgreed, eng.length);
    const at = heads[0].slice(0, upTo).findIndex((k, i) => eng[i] !== k);
    if (at !== -1) div('mutation-order', { index: at, chrome: muts.find(Boolean).head[at], engine: em.head[at] ?? null,
                                           chromeAgreed: out.variance.mutations.headAgreed });
  }

  /* Values read back: each compared only where Chrome's loads agree on it; a URL list as identities, since a query
     string can carry a per-load token. Cookie names, storage keys, the referrer and navigator are values the
     engine does not read back yet (solver/observed_world.h's read-back), stated with what Chrome saw. */
  const ev = world.values;
  if (!ev) div('values-unread', { valuesAt: world.valuesAt });
  else {
    for (const name of ['title', 'location', 'readyState', 'inlineScripts'])
      if (sameAcross((v) => v[name]) && ev[name] !== vals[0][name]) div('value-' + name, { chrome: vals[0][name], engine: ev[name] });
    const lo = Math.min(...vals.map((v) => v.elements)), hi = Math.max(...vals.map((v) => v.elements));
    if (ev.elements < lo || ev.elements > hi) div('value-elements', { chrome: lo === hi ? lo : [lo, hi], engine: ev.elements });
    for (const [name, list] of [['scriptSrc', (v) => v.scriptSrc], ['frames', (v) => v.frames]]) {
      const ids = (xs) => new Set((xs || []).map((u) => u === '' ? '' : describeUrl(u).identity));
      const S = stableOf(vals.map((v) => ids(list(v)))), e = ids(ev[name]);
      for (const u of S.stable) if (!e.has(u)) div('value-' + name + '-missing', { url: u });
      for (const u of e) if (!S.any.has(u)) div('value-' + name + '-extra', { url: u });
    }
  }
  div('values-unexported', { cookieNames: vals[0].cookieNames, localStorageKeys: vals[0].localStorageKeys,
                             referrer: vals[0].referrer, navigator: vals[0].navigator });
  return out;
}

const ids = readdirSync(censusDir).filter((f) => f.endsWith('.engine.json')).map((f) => f.slice(0, -'.engine.json'.length)).sort();
const seeds = ids.map(compareSeed);
const byKind = {};
for (const s of seeds) for (const d of s.divergences) {
  byKind[d.kind] = byKind[d.kind] || { seeds: new Set(), rows: 0 };
  byKind[d.kind].seeds.add(s.id); byKind[d.kind].rows++;
}
const doc = { censusDir, chromeDir, seeds,
              byKind: Object.fromEntries(Object.entries(byKind).map(([k, v]) => [k, { seeds: [...v.seeds], rows: v.rows }])) };
writeFileSync(join(censusDir, 'oracle.json'), JSON.stringify(doc, null, 1));

const L = [`# Differential oracle: ${censusDir} against ${chromeDir}`, ''];
L.push('## Divergences by kind', '', '| kind | rows | seeds |', '|---|---|---|');
for (const [k, v] of Object.entries(doc.byKind).sort((x, y) => y[1].seeds.length - x[1].seeds.length))
  L.push(`| ${k} | ${v.rows} | ${v.seeds.join(' ')} |`);
L.push('', '## Per seed', '');
for (const s of seeds) {
  L.push(`### ${s.id} (engine ${s.engineTerminal}; Chrome ${s.chrome} ${s.chromeCounted}/${s.chromeLoads} loads counted)`, '');
  if (s.skipped) { L.push(`Skipped: ${s.skipped}.`, ''); continue; }
  const v = s.variance;
  L.push(`Navigation status: Chrome ${v.navigation.join('/')}, engine ${s.divergences.find((d) => d.kind === 'navigation-status')?.engine ?? 'the same'}` +
         (v.documents.length > 1 ? `; Chrome's documents ${v.documents.join(', ')}, ${s.chromeCounted} of them the engine's` : '') + '. ' +
         `Chrome's own variance: requests ${v.requests.stable} stable / ${v.requests.varying} varying (per load ${v.requests.perLoad.join(', ')}), ` +
         `order ${v.orderStable ? 'stable' : 'varies'}; page errors ${v.pageErrors.stable}/${v.pageErrors.varying}; console ${v.console.stable}/${v.console.varying}; ` +
         `mutations ${v.mutations.totals.join(', ')} (kinds ${v.mutations.stableKinds}/${v.mutations.varyingKinds}); ` +
         `title ${v.values.title ? 'same' : 'varies'}, cookie names ${v.values.cookieNames ? 'same' : 'vary'}.` +
         (s.engineConsole ? ` Engine console lines: ${s.engineConsole.observed} observed world, ${s.engineConsole.forced} forced.` : ''), '');
  const first = s.divergences.find((d) => d.kind === 'request-order') ;
  if (first) L.push(`First request divergence: shared index ${first.index}: Chrome ${first.chrome}, engine ${first.engine}.`, '');
  if (s.engineMutations)
    L.push(`Engine's observed world (instance ${s.engineObserved.instance}, ${s.engineObserved.ended}, read back at ` +
           `${s.engineObserved.valuesAt}): ${s.engineMutations.total} mutation records over ${s.engineMutations.kinds} kinds; ` +
           `Chrome's loads agree on their first ${v.mutations.headAgreed} records.`, '');
  const mo = s.divergences.find((d) => d.kind === 'mutation-order');
  const rec = (r) => r ? `${r.type} ${r.target}${r.attribute ? ' @' + r.attribute : ''} +[${r.added.join(',')}] -[${r.removed.join(',')}]` : 'none';
  if (mo) L.push(`First mutation divergence: record ${mo.index}: Chrome ${rec(mo.chrome)}, engine ${rec(mo.engine)}.`, '');
  const counts = {};
  for (const d of s.divergences) counts[d.kind] = (counts[d.kind] || 0) + 1;
  L.push(Object.entries(counts).map(([k, n]) => `${k} ${n}`).join(', ') || 'No divergence.', '');
  for (const d of s.divergences.filter((d) => /^request-missing|^request-extra|^page-error|^console-(missing|extra)/.test(d.kind)).slice(0, 16))
    L.push(`- ${d.kind}: ${d.request || d.message}${d.chromeType ? ` (${d.chromeType}${d.initiator ? ', ' + d.initiator : ''}${d.declinedByEgress ? ', declined by egress' : ''})` : ''}${d.engineDest ? ` (${d.engineDest})` : ''}`);
  for (const d of s.divergences.filter((d) => /^mutation-(kind|count)|^value-/.test(d.kind)).slice(0, 24)) {
    const { kind, ...rest } = d;
    L.push(`- ${kind}: ${JSON.stringify(rest).slice(0, 300)}`);
  }
  L.push('');
}
writeFileSync(join(censusDir, 'oracle.md'), L.join('\n') + '\n');
console.log(L.slice(0, 6 + Object.keys(doc.byKind).length).join('\n'));
