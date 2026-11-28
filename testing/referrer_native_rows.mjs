// host/net/request_referrer.c against the zone's own lib/referrer-policy.js and lib/speak-as.js: every case of a
// table crossing the referrer policies with referrers, document URLs, request URLs, methods and modes is answered
// by both, and every difference is printed. The control is one case each side answers by construction: an
// `unsafe-url` referrer is the document URL stripped of its fragment.
//
//   node testing/referrer_native_rows.mjs
"use strict";
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { existsSync, mkdirSync, readFileSync } from 'node:fs';
import { createContext } from 'node:vm';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { loadZone, processSiteRpc } from '../engine/zone.mjs';

const ROOT = join(dirname(fileURLToPath(import.meta.url)), '..');
const { lexborNativeArchive } = await import('../engine/lexbor_source.mjs');
const archive = lexborNativeArchive(join(ROOT, 'engine'), 'referrer');
const SOURCES = [join(ROOT, 'host', 'net', 'request_referrer.c'), join(ROOT, 'host', 'net', 'request_referrer_answer.c'),
                 join(ROOT, 'host', 'egress', 'egress_url.c')];
const h = createHash('sha256');
for (const f of [...SOURCES, join(ROOT, 'host', 'net', 'request_referrer.h'), join(ROOT, 'host', 'egress', 'egress_url.h')])
  h.update(f).update(readFileSync(f));
const bin = join(ROOT, 'engine', '.work', 'wire-native', 'request_referrer_answer-' + h.update(archive).digest('hex').slice(0, 16));
if (!existsSync(bin)) {
  mkdirSync(dirname(bin), { recursive: true });
  execFileSync('clang', ['-std=gnu11', '-O1', '-g', '-Wall', '-Wextra', '-Werror', '-I', join(ROOT, 'engine', 'host'),
                         '-I', join(ROOT, 'engine', 'qjs'), '-I', join(ROOT, 'engine', 'lexbor', 'source'), ...SOURCES,
                         archive, '-lm', '-o', bin], { stdio: 'inherit' });
}

const Z = { console, URL, TextEncoder, TextDecoder, swRpc: processSiteRpc };
Z.self = Z; Z.globalThis = Z;
createContext(Z);
loadZone(Z);

const POLICIES = ['no-referrer', 'no-referrer-when-downgrade', 'same-origin', 'origin', 'strict-origin',
                  'origin-when-cross-origin', 'strict-origin-when-cross-origin', 'unsafe-url'];
const DOCS = ['https://a.test/p/q?x=1#frag', 'http://a.test/p', 'https://user:pw@a.test:8443/x?y', 'data:text/html,hi',
              'http://127.0.0.1:8080/local', 'https://a.test/' + 'l'.repeat(4100)];
const REFERRERS = ['client', 'https://a.test/other#f', 'https://b.test/b?c', 'about:blank', 'blob:https://a.test/u'];
const CURRENT = ['https://a.test/z', 'http://a.test/z', 'https://b.test/z', 'http://127.0.0.1/z', 'http://localhost:3000/',
                 'http://x.localhost/', 'https://a.test:8443/'];
const cases = [], oracle = [];
for (const p of POLICIES) for (const d of DOCS) for (const r of REFERRERS) for (const c of CURRENT) {
  cases.push(['referrer', r, p, d, c].join('\t'));
  oracle.push(Z.determineRequestReferrer(r, p, d, c));
}
for (const p of POLICIES) for (const o of ['https://a.test', 'http://a.test', 'null']) for (const m of ['GET', 'HEAD', 'POST', 'PUT'])
  for (const mode of ['cors', 'no-cors', 'same-origin', 'navigate']) for (const c of CURRENT) {
    cases.push(['origin', o, m, mode, c, p].join('\t'));
    oracle.push(Z.speakAsOrigin(o, m, mode, c, p));
  }
const native = execFileSync(bin, { input: cases.join('\n') + '\n' }).toString().trimEnd().split('\n');
let bad = 0;
const control = Z.determineRequestReferrer('client', 'unsafe-url', DOCS[0], CURRENT[0]);
if (control !== 'https://a.test/p/q?x=1') { console.log('  CONTROL FAILED: the oracle answered ' + control); process.exit(2); }
for (let i = 0; i < cases.length; i++) {
  const want = oracle[i] === null ? '-' : oracle[i];
  if (native[i] !== want) { bad++; if (bad <= 20) console.log(`  DIFFERS ${cases[i]}\n    oracle ${want}\n    native ${native[i]}`); }
}
console.log(`  ${cases.length} cases, ${bad} differ from lib/referrer-policy.js and lib/speak-as.js`);
process.exit(bad === 0 ? 0 : 1);
