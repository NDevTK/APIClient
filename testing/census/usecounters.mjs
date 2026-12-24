/* Chrome's use counters, which rank what is built next, and Blink's IDL files, which name the counter of a member.
 *   node testing/census/usecounters.mjs fetch <dir>          chromestatus's feature and CSS popularity, dated
 *   node testing/census/usecounters.mjs blink <dir>          Blink's IDL files at the followed Chromium's tag
 * A file's fetch date is its `.fetched.json` sidecar's; the file itself carries only each counter's last reported day. Blink
 * generates a [Measure] member's counter name: V8<Interface>_<Member>_<AttributeGetter|AttributeSetter|Method> with the member's first
 * letter upper-cased, and V8<Interface>_Constructor. A [MeasureAs=<name>] member's counter is that name.
 *   node testing/census/usecounters.mjs lacks <dir> <chrome> <visit> [<saved>...]
 * says which members Chrome's globals and prototypes have and the renderer's lack, the most used first. <dir> holds the counters and
 * Blink's files, <visit> is the renderer's example of that name, and <saved> are directories of pages' scripts:  a member without a
 * counter comes behind those with one, by how many of these name it, and last if the renderer has the name on another interface, for
 * then a script that names it mostly means that. A counter that several members share is the sum of their use, and a script's name may
 * be of its own objects: both say where to look first and no more. */

import { spawnSync } from 'node:child_process';
import { existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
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
  const tag = JSON.parse(readFileSync(join(ROOT, 'tools', 'followed_chromium.json'), 'utf8')).fullVersion;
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

/* What a page finds of its globals: the interfaces, and the own names of their prototypes and constructors. */
const MEMBERS = `
  const seen = new Set();
  const own = (of, name, skip) => { for (const key of Object.getOwnPropertyNames(of)) if (!skip.includes(key)) seen.add(name + "." + key); };
  for (const name of Object.getOwnPropertyNames(window)) {
    const of = Object.getOwnPropertyDescriptor(window, name).value;
    if (typeof of !== "function" || !of.prototype || !/^[A-Z]/.test(name)) continue;
    seen.add(name);
    own(of.prototype, name, ["constructor"]);
    own(of, name, ["length", "name", "prototype", "arguments", "caller"]);
  }
  own(window, "Window", []);
  own(document, "Document", []);
  own(location, "Location", []);`;

/* The counter of each member that Blink's files give one, by "Interface.member", a mixin's under each interface that includes it. */
function countersOf(dir) {
  const named = new Map(), mixins = new Map();
  for (const path of JSON.parse(readFileSync(join(dir, 'manifest.json'), 'utf8')).files) {
    const text = readFileSync(join(dir, 'idl', path), 'utf8').replace(/\/\*[^]*?\*\/|\/\/.*/g, '');
    for (const [, home, mixin] of text.matchAll(/(\w+)\s+includes\s+(\w+)\s*;/g)) mixins.set(mixin, [...(mixins.get(mixin) ?? []), home]);
    for (const [, home, body] of text.matchAll(/interface\s+(?:mixin\s+)?(\w+)[^{;]*\{([^]*?)\n?\};/g)) {
      for (const member of body.split(';')) {
        const attributes = member.match(/^\s*\[([^]*?)\]\s*(?=[\w(])/)?.[1] ?? '';
        const as = attributes.match(/MeasureAs\s*=\s*(\w+)/)?.[1];
        if (!as && !/\bMeasure\b/.test(attributes)) continue;
        const rest = member.replace(/^\s*\[[^]*?\]\s*(?=[\w(])/, '');
        const attribute = rest.match(/\battribute\b[^]*?(\w+)\s*$/)?.[1];
        const name = attribute ?? rest.match(/(\w+)\s*\(/)?.[1];
        if (!name) continue;
        const large = name[0].toUpperCase() + name.slice(1);
        named.set(`${home}.${name}`, as ?? `V8${home}_${large}_${attribute ? 'AttributeGetter' : 'Method'}`);
      }
    }
  }
  for (const [mixin, homes] of mixins)
    for (const [key, counter] of [...named])
      if (key.startsWith(mixin + '.')) for (const home of homes) named.set(home + key.slice(mixin.length), counter);
  return named;
}

/* How many files under the directories name each identifier behind a dot or in quotes. */
function namedIn(dirs) {
  const counts = new Map();
  let files = 0;
  const walk = dir => {
    for (const entry of readdirSync(dir, { withFileTypes: true })) {
      const path = join(dir, entry.name);
      if (entry.isDirectory()) walk(path);
      else if (/\.(m?js|html?)$/.test(entry.name)) {
        files++;
        const text = readFileSync(path, 'latin1');
        for (const name of new Set([...text.matchAll(/(?:\.|["'`])([A-Za-z_$][\w$]*)/g)].map(match => match[1]))) counts.set(name, (counts.get(name) ?? 0) + 1);
      }
    }
  };
  dirs.forEach(walk);
  return { counts, files };
}

async function lacks([dir, chrome, visit, ...saved]) {
  const { ask } = await import(new URL('../../renderer/idl/ask.mjs', import.meta.url));
  const theirs = await ask(chrome, `${MEMBERS} return [...seen];`);
  const scratch = mkdtempSync(join(os.tmpdir(), 'usecounters-'));
  writeFileSync(join(scratch, 'page.html'), `<!doctype html><script>{${MEMBERS} print("MEMBERS " + [...seen].join(" "));}</script>`);
  const ran = spawnSync(visit, [join(scratch, 'page.html')], { encoding: 'utf8', maxBuffer: 1 << 28 });
  rmSync(scratch, { recursive: true, force: true });
  const line = ran.stdout.split('\n').find(line => line.includes('MEMBERS '));
  if (!line) die(`${visit} printed no members: ${ran.stderr.slice(0, 400)}`);
  const ours = new Set(line.slice(line.indexOf('MEMBERS ') + 8).split(' '));
  const file = join(dir, 'counters', 'featurepopularity.json');
  const share = new Map(JSON.parse(readFileSync(file, 'utf8')).map(row => [row.property_name, row.day_percentage]));
  const counter = countersOf(join(dir, 'blink')), { counts, files } = namedIn(saved);
    const short = name => name.split('.').at(-1);
  const elsewhere = new Set([...ours].map(short));
  const rows = theirs.filter(name => !ours.has(name)).map(name => {
    const by = counter.get(name);
    return { name, by, share: share.get(by) ?? -1, named: elsewhere.has(short(name)) ? -1 : counts.get(short(name)) ?? 0 };
  });
  rows.sort((a, b) => b.share - a.share || b.named - a.named || (a.name < b.name ? -1 : 1));
  console.log(`# ${rows.length} of ${theirs.length} names of ${chrome} are absent; counters fetched ${fetchedOf(file)}; ${files} saved files`);
  for (const { name, by, share, named } of rows) console.log(`${share < 0 ? '-' : (share * 100).toFixed(2) + '%'}\t${named < 0 ? '-' : named}\t${name}\t${share < 0 ? '' : by}`);
}

const [cmd, ...rest] = process.argv.slice(2);
if (cmd === 'fetch') {
  if (!rest[0]) die('usage: usecounters.mjs fetch <dir>');
  fetchCounters(rest[0]);
} else if (cmd === 'blink') {
  if (!rest[0]) die('usage: usecounters.mjs blink <dir>');
  fetchBlink(resolve(rest[0]));
} else if (cmd === 'lacks') {
  if (rest.length < 3) die('usage: usecounters.mjs lacks <dir> <chrome> <visit> [<saved>...]');
  await lacks(rest);
} else die('usage: usecounters.mjs (fetch <dir> | blink <dir> | lacks <dir> <chrome> <visit> [<saved>...])');
