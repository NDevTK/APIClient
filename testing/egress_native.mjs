// The egress row tables, answered by the native egress component (host/egress_policy.c). Every zone a row
// file loads, in its own process or in a child it spawns, has its firing question (safe-fetch.js's
// `_firingDecision`) and its cross-document question answered by testing/native/egress_answer.c, fed the zone's own
// statements: the table as stated, each permission since, the attacker site and the request's facts. The
// JavaScript answer is computed beside it as the oracle and every difference is printed; the row file then reads
// the native answer as it would its own. A row file's verdicts are its own; this adds the count of questions and
// of differences, read from every process's log.
//
//   node testing/egress_native.mjs <row file> [args...]      e.g. testing/egress_rows.mjs
"use strict";
import { execFileSync, spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { existsSync, mkdirSync, readFileSync, readdirSync, rmSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = join(dirname(fileURLToPath(import.meta.url)), '..');
const HOST = join(ROOT, 'host');
const SOURCES = [join(HOST, 'egress_policy.c'), join(HOST, 'egress_url.c'), join(ROOT, 'testing', 'native', 'egress_answer.c')];

/* The driver, compiled against Lexbor's native archive and named by the digest of its own sources, so a binary is
   always the one these sources make. */
async function nativeBinary() {
  const { lexborNativeArchive } = await import('../engine/lexbor_source.mjs');
  const archive = lexborNativeArchive(join(ROOT, 'engine'), 'egress');
  const h = createHash('sha256');
  for (const f of [...SOURCES, join(HOST, 'egress_policy.h'), join(HOST, 'egress_url.h')]) h.update(f).update(readFileSync(f));
  h.update(readFileSync(join(ROOT, 'engine', 'host', 'check.h'))).update(archive);
  const dir = join(ROOT, 'engine', '.work', 'egress-native');
  const bin = join(dir, 'egress_answer-' + h.digest('hex').slice(0, 16));
  if (!existsSync(bin)) {
    mkdirSync(dir, { recursive: true });
    execFileSync('clang', ['-std=gnu11', '-O1', '-g', '-Wall', '-Wextra', '-Werror',
                           '-I', HOST, '-I', join(ROOT, 'engine', 'host'), '-I', join(ROOT, 'engine', 'qjs'),
                           '-I', join(ROOT, 'engine', 'lexbor', 'source'),
                           ...SOURCES, archive, '-lm', '-o', bin + '.tmp'],
                 { stdio: 'inherit' });
    execFileSync('mv', [bin + '.tmp', bin]);
  }
  return bin;
}

const rowFile = process.argv[2];
if (!rowFile) { console.log('usage: node testing/egress_native.mjs <row file> [args...]'); process.exit(2); }
const bin = await nativeBinary();
const logDir = join(ROOT, 'engine', '.work', 'egress-native', 'log-' + process.pid);
rmSync(logDir, { recursive: true, force: true });
mkdirSync(logDir, { recursive: true });
const register = join(ROOT, 'testing', 'egress_native_register.mjs');
const env = { ...process.env, EGRESS_NATIVE_BIN: bin, EGRESS_NATIVE_LOG: logDir,
              NODE_OPTIONS: `${process.env.NODE_OPTIONS || ''} --import=${register}`.trim() };
const run = spawnSync(process.execPath, [resolve(rowFile), ...process.argv.slice(3)], { stdio: 'inherit', env });
let asked = 0, differ = 0, zones = 0;
for (const f of readdirSync(logDir)) {
  for (const line of readFileSync(join(logDir, f), 'utf8').split('\n')) {
    if (!line) continue;
    const [kind, n] = line.split('\t');
    if (kind === 'zone') zones++;
    else if (kind === 'asked') asked += Number(n);
    else if (kind === 'differ') differ++;
  }
}
rmSync(logDir, { recursive: true, force: true });
console.log(`native egress: ${asked} questions across ${zones} zones, ${differ} differ from the JavaScript oracle` +
            ` (row file exit ${run.status})`);
process.exit(differ > 0 ? 1 : run.status === null ? 1 : run.status);
