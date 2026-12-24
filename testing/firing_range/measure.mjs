// The Firing Range measure: which of the range's client-side pages the release host proves, which of those proofs real
// Chrome fires, and which claims are false.
//
// seeds.json lists the pages of https://public-firing-range.appspot.com whose sink or source the page's own script
// holds (address, dom, urldom, the message, storage and remote-include tests); the server-reflected ones are not
// in it. Each states what is true of it in Chrome 159, decided by reading its script and not from any verdict here:
// `attackable` is `yes` where an attacker's page on another origin, or the victim's ordinary acts on it, run the
// attacker's script in it; `no` with `why`; and `reflected` where the server writes the input into the page, so the page
// to attack is another one than the seed. A proof on a page that is not attackable is a false claim, whatever ran, and
// `none` there is the right answer. The host runs each page with nothing widened, in shards of the census driver; testing/poc_chrome.mjs then
// opens every proven page's recorded attack.
//
// Usage: node testing/firing_range/measure.mjs <artifacts-dir> <out-dir> [--backstop-s 60] [--chrome <binary>]
//        node testing/firing_range/measure.mjs --report <out-dir> [<out-dir before>]
"use strict";
import { spawn } from 'node:child_process';
import { existsSync, mkdirSync, openSync, readFileSync, readdirSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { gunzipSync } from 'node:zlib';

const HERE = dirname(fileURLToPath(import.meta.url)), SEEDS = join(HERE, 'seeds.json'), SHARDS = 3;
const seeds = JSON.parse(readFileSync(SEEDS, 'utf8')).seeds, ids = seeds.map((s) => s.id);

const run = (args, out) => new Promise((r) => spawn(process.execPath, args, { stdio: ['ignore', out, out] }).on('exit', r));

// Each page's verdict: `proven` with its sinks, `died` with why its renderer ended, or `none`.
function verdicts(dir) {
  const rows = new Map();
  for (const shard of readdirSync(dir).filter((d) => /^shard\d$/.test(d))) {
    for (const f of readdirSync(join(dir, shard)).filter((n) => n.endsWith('.result.json.gz'))) {
      const id = f.slice(0, -'.result.json.gz'.length);
      const { found, solving, gone } = JSON.parse(gunzipSync(readFileSync(join(dir, shard, f))));
      if (!solving) {
        const { terminal } = JSON.parse(readFileSync(join(dir, shard, `${id}.engine.json`), 'utf8'));
        rows.set(id, `not solved: ${terminal.file ?? ''} ${(terminal.message ?? terminal.kind).slice(0, 160)}`);
        continue;
      }
      const acts = (s) => s.attack.filter((step) => step.step === 'act');
      const act = ({ kind, key, target }) => (kind === 'press' ? `Tab and ${key} at ${target}` : `${kind} ${target}`);
      const texts = [...new Set(found.map((s) => `${s.sink} <- ${s.source.slice(0, 46)}${acts(s).length ? ` then ${acts(s).map(act).join(', ')}` : ''}`))].sort().join('; ');
      const asked = found.some((s) => !s.notAsked);
      rows.set(id, texts ? `proven${asked ? '' : ' (server not asked)'} ${texts}` : gone.length ? `died ${gone[0].slice(0, 160)}` : 'none');
    }
  }
  const chrome = join(dir, 'chrome.json'), fired = new Map();
  if (existsSync(chrome))
    for (const r of JSON.parse(readFileSync(chrome, 'utf8'))) fired.set(r.page, fired.get(r.page) || r.fired || (r.performed ? 'did not fire' : 'not performed') );
  return new Map(ids.map((id) => {
    const v = rows.get(id) ?? 'no result';
    const c = v.startsWith('proven') && fired.has(id) ? (fired.get(id) === true ? 'fired' : fired.get(id)) : null;
    return [id, c ? `${v} | Chrome: ${c}` : v];
  }));
}

function report(dir, before) {
  const now = verdicts(dir), was = before && verdicts(before), count = {};
  const alike = (a, b) => (/\| Chrome:/.test(a) === /\| Chrome:/.test(b) ? a === b : a.split(' | Chrome:')[0] === b.split(' | Chrome:')[0]);
  for (const [id, v] of now) {
    const key = v.split(' ')[0] + (/\| Chrome: (.*)$/.exec(v)?.[0].slice(1) ?? '');
    count[key] = (count[key] ?? 0) + 1;
    if (!was) console.log(`${id} | ${v}`);
    else if (!alike(was.get(id), v)) console.log(`${id}\n  before ${was.get(id)}\n  now    ${v}`);
  }
  console.log(Object.entries(count).map(([k, n]) => `${n} ${k}`).join(', '));
  const proven = ({ id }) => now.get(id).startsWith('proven'), of = (a) => seeds.filter((s) => s.attackable === a);
  const yes = of('yes'), missed = yes.filter((s) => !proven(s)), wrong = of('no').filter(proven);
  const unasked = yes.filter((s) => now.get(s.id).startsWith('proven (server not asked)')).length;
  console.log(`${yes.length - missed.length} of ${yes.length} attackable pages proven (${unasked} with the server not asked), ` +
    `${missed.length} missed, ${wrong.length} claims on the ${of('no').length} pages that are not attackable, ` +
    `${of('reflected').filter(proven).length} of the ${of('reflected').length} the server writes the input into proven`);
  for (const s of missed) console.log(`missed ${s.id} | ${now.get(s.id)}`);
  for (const s of wrong) console.log(`FALSE CLAIM ${s.id} | ${now.get(s.id)}\n  not attackable: ${s.why}`);
  if (wrong.length) process.exitCode = 1;
}

const args = process.argv.slice(2);
if (args[0] === '--report') {
  report(args[1], args[2]);
} else {
  const flag = (n, d) => { const i = args.indexOf(n); return i < 0 ? d : args.splice(i, 2)[1]; };
  const backstop = flag('--backstop-s', '60'), chrome = flag('--chrome', null), [artifacts, dir] = args;
  if (!artifacts || !dir) throw new Error('usage: measure.mjs <artifacts-dir> <out-dir> [--backstop-s s] [--chrome binary]');
  mkdirSync(dir, { recursive: true });
  const codes = await Promise.all(Array.from({ length: SHARDS }, (_, k) => run([join(HERE, '../census/census.mjs'), 'run',
    artifacts, join(dir, `shard${k}`), '--seeds', SEEDS, '--only', ids.filter((_, i) => i % SHARDS === k).join(','),
    '--backstop-s', backstop, '--chrome-loads', '0'], openSync(join(dir, `shard${k}.log`), 'w'))));
  if (codes.some((c) => c !== 0)) console.log(`the census shards ended ${codes}; their logs are in ${dir}`);
  if (chrome) await run([join(HERE, '../poc_chrome.mjs'), chrome, join(dir, 'chrome.json'), dir], 'inherit');
  report(dir);
}
