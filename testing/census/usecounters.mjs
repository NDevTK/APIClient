/* Chrome's use counters, which rank what is built next, and Blink's IDL files, which name the counter of a member.
 *   node testing/census/usecounters.mjs fetch <dir>          chromestatus's feature and CSS popularity, dated
 *   node testing/census/usecounters.mjs blink <dir>          Blink's IDL files at the followed Chromium's tag
 * A file's fetch date is its `.fetched.json` sidecar's; the file itself carries only each counter's last reported day. Blink
 * generates a [Measure] member's counter name: V8<Interface>_<Member>_<AttributeGetter|AttributeSetter|Method> with the member's first
 * letter upper-cased, and V8<Interface>_Constructor. A [MeasureAs=<name>] member's counter is that name.
 *
 * Named residual. Not covered: the counters joined with the members that the renderer lacks. The next diff reads those from
 * renderer/idl and the interfaces' own lists. Until then nothing states the share of pages that reach an absent member. */

import { spawnSync } from 'node:child_process';
import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import os from 'node:os';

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

/* Every .idl under third_party/blink/renderer at the followed Chromium's tag (tools/followed_chromium.json),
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

const [cmd, ...rest] = process.argv.slice(2);
if (cmd === 'fetch') {
  if (!rest[0]) die('usage: usecounters.mjs fetch <dir>');
  fetchCounters(rest[0]);
} else if (cmd === 'blink') {
  if (!rest[0]) die('usage: usecounters.mjs blink <dir>');
  fetchBlink(resolve(rest[0]));
} else die('usage: usecounters.mjs (fetch <dir> | blink <dir>)');
