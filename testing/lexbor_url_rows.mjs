// Lexbor's URL module against WPT's url/resources/urltestdata.json: every row with an input is parsed (against its
// base when the row names one) and its href, search and hash are compared with the row's. The rows are the
// corpus the url/ tests read; the controls are one row each that must agree and one invented row that must not.
//
//   node testing/lexbor_url_rows.mjs [--wpt <checkout>]     (default engine/.work/wpt)
"use strict";
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { existsSync, mkdirSync, readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { lexborNativeArchive } from '../engine/lexbor_source.mjs';

const ROOT = join(dirname(fileURLToPath(import.meta.url)), '..');
const wpt = process.argv[2] === '--wpt' ? process.argv[3] : join(ROOT, 'engine', '.work', 'wpt');
const data = join(wpt, 'url', 'resources', 'urltestdata.json');
if (!existsSync(data)) { console.log('  no WPT checkout at ' + wpt + ' (url/resources/urltestdata.json)'); process.exit(2); }
const archive = lexborNativeArchive(join(ROOT, 'engine'), 'url-rows');
const SRC = join(ROOT, 'testing', 'native', 'lexbor_url_rows.c');
const bin = join(ROOT, 'engine', '.work', 'url-rows', 'lexbor_url_rows-' +
                 createHash('sha256').update(readFileSync(SRC)).update(archive).digest('hex').slice(0, 16));
if (!existsSync(bin)) {
  mkdirSync(dirname(bin), { recursive: true });
  execFileSync('clang', ['-std=gnu11', '-O1', '-g', '-Wall', '-Wextra', '-Werror', '-I', join(ROOT, 'engine', 'lexbor', 'source'),
                         SRC, archive, '-lm', '-o', bin], { stdio: 'inherit' });
}

const hex = (s) => Buffer.from(s, 'utf8').toString('hex');
const unhex = (h) => Buffer.from(h, 'hex').toString('utf8');
const rows = JSON.parse(readFileSync(data, 'utf8')).filter((r) => typeof r === 'object' && 'input' in r);
const control = { input: 'https://a.test/p?q#frag', base: null, href: 'https://a.test/p?q#frag', search: '?q', hash: '#frag' };
const invented = { input: 'https://a.test/p?q', base: null, href: 'https://a.test/p?q', search: '?q', hash: '#invented' };
const all = [control, invented, ...rows];
const out = execFileSync(bin, { input: all.map((r) => hex(r.input) + '\t' + (r.base === null ? '-' : hex(r.base))).join('\n') + '\n',
                                maxBuffer: 1 << 26 }).toString().trimEnd().split('\n');
const verdict = (r, line) => {
  if (r.failure) return line === 'failure' ? [] : ['failure'];
  if (line === 'failure') return ['parsed'];
  const [href, search, hash] = line.split('\t').map(unhex);
  return [['href', href], ['search', search], ['hash', hash]].filter(([k, v]) => v !== r[k]).map(([k, v]) => k + ' ' + JSON.stringify(v));
};
if (verdict(control, out[0]).length) { console.log('  CONTROL FAILED: ' + verdict(control, out[0])); process.exit(2); }
if (!verdict(invented, out[1]).length) { console.log('  CONTROL FAILED: the invented hash agreed'); process.exit(2); }
const byField = { href: 0, search: 0, hash: 0, failure: 0, parsed: 0 };
let bad = 0;
for (let i = 2; i < all.length; i++) {
  const d = verdict(all[i], out[i]);
  if (!d.length) continue;
  bad++;
  for (const k of d) byField[k.split(' ')[0]]++;
  if (bad <= 25) console.log(`  DIFFERS ${JSON.stringify(all[i].input)} base ${JSON.stringify(all[i].base)}: ${d.join('; ')}`);
}
console.log(`  ${rows.length} rows, ${bad} differ (by field: ${JSON.stringify(byField)})`);
process.exit(bad === 0 ? 0 : 1);
