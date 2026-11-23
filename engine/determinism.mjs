/* Whether one run of a document is a function of its inputs: the native fixture runs `doc` in a fresh instance and
 * again in a second one handed the first's `environment` document (solver/env_record.h), then re-fires the first
 * run's finding recipe, which carries that environment, in two more; each pair's result documents must agree, and
 * the re-fires must state the environment the first run drew.
 *   node engine/determinism.mjs <native binary> <doc> [--out <dir>] [--timeout <s>]
 * A record the engine emits (every top-level key without `_`) must be byte-identical. The engine's census (the
 * `_` keys) must be identical apart from the leaves VOLATILE names, which measure the host rather than the run.
 * A run's own exit status is its probe table's verdict and is printed, not compared.
 * Exit 0 when every comparison agrees, 1 when one differs (each differing leaf printed), 2 when a run failed. */

import { spawn } from 'node:child_process';
import { writeFileSync, mkdirSync, mkdtempSync } from 'node:fs';
import { join } from 'node:path';
import { tmpdir } from 'node:os';

/* Leaves that measure the host, by leaf name: wall time, the host's RAM, and allocator bytes. */
const VOLATILE = [
  /Us$/,
  /^ram(Ceiling|Limit|NonHeap)KiB$/,
  /^(liveKiB|liveOwnersKiB|jsOwnersKiB|jsFlowBornKiB|arenaKiB|classFreeKiB|cLiveKiB|cResidueBytes)$/,
];
const volatileLeaf = (path) => {
  const parts = path.split('/');
  return parts.some((p) => VOLATILE.some((re) => re.test(p)));
};

function argv() {
  const a = process.argv.slice(2), o = { out: null, timeout: 900 };
  if (a.length < 2) throw new Error('usage: node engine/determinism.mjs <native binary> <doc> [--out <dir>] [--timeout <s>]');
  o.bin = a[0]; o.doc = a[1];
  for (let i = 2; i < a.length; i += 2) {
    if (a[i] === '--out') o.out = a[i + 1];
    else if (a[i] === '--timeout') o.timeout = Number(a[i + 1]);
    else throw new Error(`determinism.mjs: unknown argument ${a[i]}`);
  }
  return o;
}

/* One fresh instance: the process's own exit status and its last @RESULT document, its log kept in `log`. */
function run(bin, args, log, timeoutS) {
  return new Promise((resolve) => {
    const child = spawn(bin, args, { stdio: ['ignore', 'pipe', 'pipe'] });
    const chunks = [];
    const timer = setTimeout(() => child.kill('SIGKILL'), timeoutS * 1000);
    child.stdout.on('data', (b) => chunks.push(b));
    child.stderr.on('data', (b) => chunks.push(b));
    child.on('close', (code, signal) => {
      clearTimeout(timer);
      const text = Buffer.concat(chunks).toString('utf8');
      writeFileSync(log, text);
      const line = text.split('\n').filter((l) => l.startsWith('@RESULT ')).pop();
      resolve({ code, signal, result: line ? JSON.parse(line.slice(8)) : null });
    });
  });
}

function leaves(a, b, path, out) {
  if (typeof a !== typeof b || Array.isArray(a) !== Array.isArray(b) || (a === null) !== (b === null)) {
    out.push([path, a, b]);
  } else if (Array.isArray(a)) {
    if (a.length !== b.length) out.push([path + '#length', a.length, b.length]);
    for (let i = 0; i < Math.min(a.length, b.length); i++) leaves(a[i], b[i], `${path}/${i}`, out);
  } else if (a !== null && typeof a === 'object') {
    for (const k of [...new Set([...Object.keys(a), ...Object.keys(b)])].sort()) {
      if (!(k in a) || !(k in b)) out.push([`${path}/${k}`, a[k], b[k]]);
      else leaves(a[k], b[k], `${path}/${k}`, out);
    }
  } else if (a !== b) {
    out.push([path, a, b]);
  }
}

/* The leaves on which two result documents disagree, split into emitted records, census, and volatile. */
function compare(x, y) {
  const all = [];
  leaves(x, y, '', all);
  const emitted = all.filter(([p]) => !p.startsWith('/_'));
  const census = all.filter(([p]) => p.startsWith('/_') && !volatileLeaf(p));
  return { emitted, census, volatile: all.length - emitted.length - census.length };
}

function report(name, c) {
  const bad = c.emitted.length + c.census.length;
  console.log(`${name}: ${bad === 0 ? 'AGREE' : 'DIFFER'} — ${c.emitted.length} emitted leaf(s), ` +
              `${c.census.length} census leaf(s), ${c.volatile} volatile leaf(s) differ`);
  for (const [p, a, b] of [...c.emitted, ...c.census].slice(0, 40))
    console.log(`  ${p}: ${JSON.stringify(a)?.slice(0, 160)} | ${JSON.stringify(b)?.slice(0, 160)}`);
  return bad === 0;
}

const o = argv();
const out = o.out ?? mkdtempSync(join(tmpdir(), `determinism-${o.doc}-`));
mkdirSync(out, { recursive: true });
const pair = (args, tag) => Promise.all([1, 2].map((i) => run(o.bin, args, join(out, `${tag}-${i}.log`), o.timeout)));
/* The `environment` a result states, refused as a run failure when absent: the engine emits it on every document. */
const environmentOf = (r, tag) => {
  if (!Array.isArray(r.environment)) { console.log(`${tag}: its result states no environment`); process.exit(2); }
  return r.environment;
};
const failed = (rs, tag, from = 1) => rs.some((r, i) => {
  console.log(`${tag}-${i + from}: exit ${r.code}${r.signal ? ` signal ${r.signal}` : ''}${r.result ? '' : ', no @RESULT'}`);
  return r.signal !== null || !r.result;
});

const first = await run(o.bin, ['--doc', o.doc], join(out, 'explore-1.log'), o.timeout);
if (failed([first], 'explore')) process.exit(2);
const drawn = environmentOf(first.result, 'explore-1');
const envFile = join(out, 'environment.txt');
writeFileSync(envFile, drawn.map((e) => `${e.api} ${e.call} ${e.value}\n`).join(''));
const second = await run(o.bin, ['--doc', o.doc, '--environment', envFile], join(out, 'explore-2.log'), o.timeout);
if (failed([second], 'explore', 2)) process.exit(2);
const explore = [first, second];
let agree = report('explore twice', compare(explore[0].result, explore[1].result));
const fired = (explore[0].result.securitySinks ?? []).find((s) => typeof s.recipe === 'string');
if (!fired) {
  console.log('refire: NOT ASKED — the exploring run fired no finding with a recipe');
} else {
  const recipe = join(out, 'recipe.hex');
  writeFileSync(recipe, fired.recipe + '\n');
  const refire = await pair(['--doc', o.doc, '--refire-recipe', recipe], 'refire');
  if (failed(refire, 'refire')) process.exit(2);
  agree = report('refire twice', compare(refire[0].result, refire[1].result)) && agree;
  const stated = JSON.stringify(environmentOf(refire[0].result, 'refire-1'));
  const same = stated === JSON.stringify(drawn);
  console.log(`refire environment: ${same ? 'AGREE' : 'DIFFER'} — ${stated} | ${JSON.stringify(drawn)}`);
  agree = same && agree;
}
console.log(`determinism ${o.doc}: ${agree ? 'AGREE' : 'DIFFER'} (logs in ${out})`);
process.exit(agree ? 0 : 1);
