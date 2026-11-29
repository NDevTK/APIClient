/* The differential oracle's comparison: what the followed Chrome observed loading each seed (chrome_observe.cjs)
 * against the engine's observed world on the same seed (census.mjs's <id>.engine.json and <id>.result.json.gz).
 *   node testing/census/oracle.mjs <census-out-dir> <chrome-dir>
 * writes <census-out-dir>/oracle.{json,md}. A Chrome load counts when its navigation answered 2xx/3xx and its
 * renderer did not crash. Live pages vary between loads, so each kind compares identities, never bytes: a
 * request is its method and identity.cjs's identity, a page error its message with digit runs folded, and a
 * fact is STABLE when every counted Chrome load observed it and VARYING when only some did. A divergence is
 * stated against the stable set; Chrome's own variance is stated beside it, so an engine difference that falls
 * inside what Chrome itself varies on is read as such.
 *
 * The engine's observed world is the unforced run. Its requests are the zone's `@SEND`s: under the egress
 * default only the page's own acts on its unforced run are sent, and a forced world's request is `@DECLINED`
 * (CLAUDE.md, Attacker sources). An observation the engine does not export for that world is reported as
 * `unexported`, with what Chrome saw, never as an agreement or a zero. */

import { existsSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { gunzipSync } from 'node:zlib';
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

function compareSeed(id) {
  const engine = JSON.parse(readFileSync(join(censusDir, id + '.engine.json'), 'utf8'));
  const resFile = join(censusDir, id + '.result.json.gz');
  const result = existsSync(resFile) ? JSON.parse(gunzipSync(readFileSync(resFile)).toString('utf8')) : null;
  const dir = join(chromeDir, id);
  const all = existsSync(dir) ? readdirSync(dir).filter((f) => /^chrome-\d+\.json$/.test(f)).sort()
    .map((f) => JSON.parse(readFileSync(join(dir, f), 'utf8'))) : [];
  const loads = all.filter((l) => !l.crashed && l.nav && typeof l.nav.status === 'number' && l.nav.status >= 200 && l.nav.status < 400);
  const out = { id, engineTerminal: engine.terminal.kind, engineRevision: engine.revision, chromeLoads: all.length,
                chromeCounted: loads.length, chrome: all[0] ? all[0].chrome : null, divergences: [], variance: {} };
  if (!loads.length) { out.skipped = all.length ? 'no Chrome load answered 2xx/3xx' : 'no Chrome capture'; return out; }
  const div = (kind, detail) => out.divergences.push({ kind, ...detail });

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

  /* Page errors. The engine's `pageErrors` is the instance's whole list, the page's own across every world;
     `observedPageErrors`, where the result carries it, is the unforced run's. */
  const E = stableOf(loads.map((l) => new Set(l.errors.map((e) => fold(e.message)))));
  out.variance.pageErrors = { stable: E.stable.size, varying: E.varying.size };
  const engErrList = result && Array.isArray(result.observedPageErrors) ? result.observedPageErrors
                   : engine.pageErrors;
  out.engineErrorsWorld = result && Array.isArray(result.observedPageErrors) ? 'observed' : 'every world';
  if (engErrList === null) div('page-errors-unexported', { chrome: [...E.stable] });
  else {
    const engErr = new Set(engErrList.map((m) => fold(String(m).replace(/^Uncaught /, ''))));
    for (const m of E.stable) if (![...engErr].some((e) => e.includes(m) || m.includes(e))) div('page-error-missing', { message: m });
    for (const m of engErr) if (![...E.any].some((c) => c.includes(m) || m.includes(c))) div('page-error-extra', { message: m });
  }

  /* What the engine does not export for its observed world: stated with what Chrome saw. */
  const C = stableOf(loads.map((l) => new Set(l.console.map((c) => c.type + ' ' + fold(c.text)))));
  out.variance.console = { stable: C.stable.size, varying: C.varying.size };
  const muts = loads.map((l) => l.document && l.document.mutations ? l.document.mutations : null);
  const M = stableOf(muts.map((m) => new Set(m ? Object.keys(m.counts) : [])));
  out.variance.mutations = { totals: muts.map((m) => m ? m.total : null), stableKinds: M.stable.size, varyingKinds: M.varying.size };
  const vals = loads.map((l) => l.document || {});
  const sameAcross = (f) => vals.every((v) => JSON.stringify(f(v)) === JSON.stringify(f(vals[0])));
  out.variance.values = { title: sameAcross((v) => v.title), location: sameAcross((v) => v.location),
                          cookieNames: sameAcross((v) => v.cookieNames) };
  const observed = result && result.observedWorld ? result.observedWorld : null;
  if (!observed) {
    div('console-unexported', { chromeStable: C.stable.size, first: [...C.stable].slice(0, 3) });
    div('mutations-unexported', { chromeStableKinds: M.stable.size, chromeTotals: out.variance.mutations.totals });
    div('values-unexported', { title: vals[0].title, location: vals[0].location, cookieNames: vals[0].cookieNames });
  } else {
    for (const [name, f] of [['title', (v) => v.title], ['location', (v) => v.location]])
      if (name in observed && sameAcross(f) && observed[name] !== f(vals[0]))
        div('value-' + name, { chrome: f(vals[0]), engine: observed[name] });
  }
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
  L.push(`Chrome's own variance: requests ${v.requests.stable} stable / ${v.requests.varying} varying (per load ${v.requests.perLoad.join(', ')}), ` +
         `order ${v.orderStable ? 'stable' : 'varies'}; page errors ${v.pageErrors.stable}/${v.pageErrors.varying}; console ${v.console.stable}/${v.console.varying}; ` +
         `mutations ${v.mutations.totals.join(', ')} (kinds ${v.mutations.stableKinds}/${v.mutations.varyingKinds}); ` +
         `title ${v.values.title ? 'same' : 'varies'}, cookie names ${v.values.cookieNames ? 'same' : 'vary'}. Engine page errors read from ${s.engineErrorsWorld}.`, '');
  const first = s.divergences.find((d) => d.kind === 'request-order') ;
  if (first) L.push(`First request divergence: shared index ${first.index}: Chrome ${first.chrome}, engine ${first.engine}.`, '');
  const counts = {};
  for (const d of s.divergences) counts[d.kind] = (counts[d.kind] || 0) + 1;
  L.push(Object.entries(counts).map(([k, n]) => `${k} ${n}`).join(', ') || 'No divergence.', '');
  for (const d of s.divergences.filter((d) => /^request-missing|^request-extra|^page-error/.test(d.kind)).slice(0, 12))
    L.push(`- ${d.kind}: ${d.request || d.message}${d.chromeType ? ` (${d.chromeType}${d.initiator ? ', ' + d.initiator : ''}${d.declinedByEgress ? ', declined by egress' : ''})` : ''}${d.engineDest ? ` (${d.engineDest})` : ''}`);
  L.push('');
}
writeFileSync(join(censusDir, 'oracle.md'), L.join('\n') + '\n');
console.log(L.slice(0, 6 + Object.keys(doc.byKind).length).join('\n'));
