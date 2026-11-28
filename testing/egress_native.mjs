// The egress row tables, answered by the native egress component (host/zone/src/egress_policy.rs). Every zone a
// row file loads, in its own process or in a child it spawns, has its firing question (safe-fetch.js's
// `_firingDecision`) and its cross-document question answered by testing/native/egress_answer.rs, fed the zone's
// own statements: the table as stated, each permission since, the attacker site and the request's facts. The
// JavaScript answer is computed beside it as the oracle and every difference is printed; the row file then reads
// the native answer as it would its own. A row file's verdicts are its own; this adds the count of questions and
// of differences, read from every process's log.
//
//   node testing/egress_native.mjs <row file> [args...]      e.g. testing/egress_rows.mjs
"use strict";
import { spawnSync } from 'node:child_process';
import { mkdirSync, readFileSync, readdirSync, rmSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { hostExample } from '../engine/native_host.mjs';
import { objStore } from '../engine/obj_store.mjs';

const ROOT = join(dirname(fileURLToPath(import.meta.url)), '..');

const rowFile = process.argv[2];
if (!rowFile) { console.log('usage: node testing/egress_native.mjs <row file> [args...]'); process.exit(2); }
const bin = hostExample(ROOT, objStore(join(ROOT, 'engine')), 'apiclient-zone', 'egress_answer');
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
