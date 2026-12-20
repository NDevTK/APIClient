// The native send's wire against real Chrome's: Chrome navigates to testing/wire_capture.mjs's endpoint, then
// testing/native/net_send_replay.rs sends the same requests, in arrival order with the header lists Chrome sent,
// through the sandboxed network process (host/net_process, driven over apiclient-net's protocol) in one
// partition to a fresh endpoint on the same port, and the two captures are compared. Both binaries are built in
// the host-dev profile, debug assertions on.
//
//   node testing/wire_native.mjs --chrome <binary>
"use strict";
import { spawn } from 'node:child_process';
import { existsSync, mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { hostBin, hostExample } from '../engine/native_host.mjs';
import { objStore } from '../engine/obj_store.mjs';

const ROOT = join(dirname(fileURLToPath(import.meta.url)), '..');
const CAPTURE = join(ROOT, 'testing', 'wire_capture.mjs');
const PORT = 48460;

const args = {};
for (let i = 2; i < process.argv.length; i += 2) args[process.argv[i].replace(/^--/, '')] = process.argv[i + 1];
if (!args.chrome) {
  console.log('usage: node testing/wire_native.mjs --chrome <binary>');
  process.exit(2);
}
const store = objStore(join(ROOT, 'engine'));
const processBin = hostBin(ROOT, store, 'apiclient-net-process', 'apiclient-net-process');
const replayBin = hostExample(ROOT, store, 'apiclient-net', 'net_send_replay');

const run = (cmd, argv, opts = {}) => new Promise((resolve) => {
  const c = spawn(cmd, argv, { stdio: ['pipe', 'pipe', 'inherit'], ...opts });
  let out = '';
  c.stdout.on('data', (d) => { out += d; });
  c.on('exit', (code) => resolve({ code, out }));
  if (opts.input !== undefined) c.stdin.end(opts.input);
});

// The network process's sandbox, armed: once sealed it attempts an exec, which its OS's policy must end as the
// sandbox's policy kill.
const work = mkdtempSync(join(tmpdir(), 'wire-native-'));
const control = await run(replayBin, ['--sandbox-control', processBin]);
process.stdout.write(control.out);
if (control.code !== 0) { console.log('  CONTROL FAILED: the sandboxed network process\'s exec was not its policy kill'); process.exit(2); }

const chromeLog = join(work, 'chrome.jsonl'), nativeLog = join(work, 'native.jsonl');
await run(process.execPath, [CAPTURE, '--chrome', args.chrome, chromeLog, String(PORT)]);

const conns = new Map();
for (const l of readFileSync(chromeLog, 'utf8').split('\n')) if (l) { const c = JSON.parse(l); conns.set(c.seq, c); }
const requests = [...conns.values()].sort((a, b) => a.seq - b.seq)
  .flatMap((c) => (c.h2 ? c.h2.frames.filter((f) => f.fields) : []));
if (requests.length === 0) { console.log('  CONTROL FAILED: Chrome sent no request to the endpoint'); process.exit(2); }

const server = spawn(process.execPath, [CAPTURE, String(PORT), nativeLog, work], { stdio: 'inherit' });
while (!existsSync(join(work, 'c.pem'))) await new Promise((r) => setTimeout(r, 100));
await new Promise((r) => setTimeout(r, 500));
// Each request's RequestPriority from its HEADERS weight (Spdy3PriorityToHttp2Weight's values) and its incremental
// flag from its `priority` field, which the network process derives again, so that field is not replayed.
const PRIORITY_OF_WEIGHT = { 256: 'HIGHEST', 220: 'MEDIUM', 183: 'LOW', 147: 'LOWEST', 110: 'IDLE', 74: 'THROTTLED' };
const lines = [`endpoint\twire.test:${PORT}:127.0.0.1`];
for (const r of requests) {
  const pseudo = Object.fromEntries(r.fields.filter(([n]) => n.startsWith(':')).map(([n, v]) => [n, v]));
  const priority = PRIORITY_OF_WEIGHT[r.priority.weight];
  if (!priority) { console.log(`  CONTROL FAILED: Chrome sent HEADERS weight ${r.priority.weight}, no RequestPriority's`); process.exit(2); }
  const field = r.fields.find(([n]) => n === 'priority');
  const incremental = field && field[1].split(',').some((m) => /^\s*i(=\?1)?\s*$/.test(m)) ? 1 : 0;
  lines.push(`request\t${pseudo[':method']}\thttps://${pseudo[':authority']}${pseudo[':path']}\t${priority}\t${incremental}`);
  for (const [n, v] of r.fields) if (!n.startsWith(':') && n !== 'priority') lines.push(`header\t${n}\t${v}`);
  lines.push('send');
}
const replay = await run(replayBin, [processBin, join(work, 'c.pem'), 'https://wire.test'], { input: lines.join('\n') + '\n',
                                                       env: { ...process.env, NO_PROXY: 'wire.test', no_proxy: 'wire.test' } });
server.kill('SIGTERM');
await new Promise((r) => server.on('exit', r));
process.stdout.write(replay.out);
const cmp = await run(process.execPath, [CAPTURE, '--compare', chromeLog, nativeLog]);
process.stdout.write(cmp.out);
rmSync(work, { recursive: true, force: true });
// A send that failed put nothing on the wire to compare, so it fails the comparison as a crash of either does.
const failed = replay.out.split('\n').filter((l) => l.startsWith('error\t')).length;
if (failed) console.log(`  FAILED: ${failed} of the replayed requests were not sent, so their wire was not compared`);
if (cmp.code !== 0) console.log('  FAILED: the comparison did not complete (status ' + cmp.code + ')');
process.exit(replay.code === 0 && cmp.code === 0 && !failed ? 0 : 1);
