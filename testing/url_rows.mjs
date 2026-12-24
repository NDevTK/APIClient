// The two URL parsers this product runs, against WPT's url/resources/urltestdata.json: the engine's
// (engine/host/browser/core/url/url.c, inside its sandbox, driven by the native program's `--url-rows`) and
// url/ (the trusted zone's and the renderer's). Every row with an input is parsed
// (against its base when the row names one) and its href, search and hash are compared with the row's; then the
// two parsers' answers are compared with each other. The rows are the corpus the url/ tests read; the controls
// are one row each that must agree and one invented row that must not, run through each parser.
//
//   node testing/url_rows.mjs [--wpt <checkout>] [--engine <native program>]
//     (defaults engine/.work/wpt and engine/host/out/qjs-native-none, which `node engine/build.mjs` writes)
"use strict";
import { execFileSync } from 'node:child_process';
import { existsSync, readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { hostExample } from '../engine/native_host.mjs';
import { objStore } from '../engine/obj_store.mjs';

const ROOT = join(dirname(fileURLToPath(import.meta.url)), '..');
const arg = (flag, dflt) => { const i = process.argv.indexOf(flag); return i > 0 ? process.argv[i + 1] : dflt; };
const wpt = arg('--wpt', join(ROOT, 'engine', '.work', 'wpt'));
const engine = arg('--engine', join(ROOT, 'engine', 'host', 'out', 'qjs-native-none'));
const data = join(wpt, 'url', 'resources', 'urltestdata.json');
if (!existsSync(data)) { console.log('  no WPT checkout at ' + wpt + ' (url/resources/urltestdata.json)'); process.exit(2); }

if (!existsSync(engine)) { console.log('  no native engine program at ' + engine); process.exit(2); }
const PARSERS = [['engine', [engine, ['--url-rows']]],
                 ['zone', [hostExample(ROOT, objStore(join(ROOT, 'engine')), 'apiclient-zone', 'zone_url_rows'), []]]];

const hex = (s) => Buffer.from(s, 'utf8').toString('hex');
const unhex = (h) => Buffer.from(h, 'hex').toString('utf8');
const rows = JSON.parse(readFileSync(data, 'utf8')).filter((r) => typeof r === 'object' && 'input' in r);
const control = { input: 'https://a.test/p?q#frag', base: null, href: 'https://a.test/p?q#frag', search: '?q', hash: '#frag' };
const invented = { input: 'https://a.test/p?q', base: null, href: 'https://a.test/p?q', search: '?q', hash: '#invented' };
const all = [control, invented, ...rows];
const input = all.map((r) => hex(r.input) + '\t' + (r.base === null ? '-' : hex(r.base))).join('\n') + '\n';
const verdict = (r, line) => {
  if (r.failure) return line === 'failure' ? [] : ['failure'];
  if (line === 'failure') return ['parsed'];
  const [href, search, hash] = line.split('\t').map(unhex);
  return [['href', href], ['search', search], ['hash', hash]].filter(([k, v]) => v !== r[k]).map(([k, v]) => k + ' ' + JSON.stringify(v));
};
let rev = 'unknown';
try { rev = execFileSync('git', ['-C', wpt, 'rev-parse', 'HEAD'], { encoding: 'utf8' }).trim(); } catch { /* not a git checkout */ }
console.log(`  WPT ${rev}`);
const answers = {};
let bad = 0;
for (const [name, [bin, argv]] of PARSERS) {
  const out = execFileSync(bin, argv, { input, maxBuffer: 1 << 26 }).toString().trimEnd().split('\n');
  if (verdict(control, out[0]).length) { console.log(`  ${name} CONTROL FAILED: ${verdict(control, out[0])}`); process.exit(2); }
  if (!verdict(invented, out[1]).length) { console.log(`  ${name} CONTROL FAILED: the invented hash agreed`); process.exit(2); }
  answers[name] = out;
  const byField = { href: 0, search: 0, hash: 0, failure: 0, parsed: 0 };
  let n = 0;
  for (let i = 2; i < all.length; i++) {
    const d = verdict(all[i], out[i]);
    if (!d.length) continue;
    n++;
    for (const k of d) byField[k.split(' ')[0]]++;
    console.log(`  ${name} DIFFERS ${JSON.stringify(all[i].input)} base ${JSON.stringify(all[i].base)}: ${d.join('; ')}`);
  }
  bad += n;
  console.log(`  ${name}: ${rows.length} rows, ${n} differ from WPT (by field: ${JSON.stringify(byField)})`);
}
let between = 0;
for (let i = 2; i < all.length; i++) if (answers.engine[i] !== answers.zone[i]) between++;
console.log(`  engine and zone answer ${between} of ${rows.length} rows differently`);
process.exit(bad === 0 ? 0 : 1);
