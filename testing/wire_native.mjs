// The native send's wire against real Chrome's: Chrome navigates to testing/wire_capture.mjs's endpoint, then
// testing/native/net_send_replay.rs sends the same requests, in arrival order with the header lists Chrome sent,
// through host/net (apiclient-net) in one partition to a fresh endpoint on the same port, and the two captures
// are compared. The stack is libcurl-impersonate: by default the tree engine/curl_impersonate.mjs builds from
// pinned sources, or an include directory and a static archive exporting its curl_easy_* (with the libraries
// it links, in link order) named on the line. The driver is built in the host-dev profile, debug assertions on.
//
//   node testing/wire_native.mjs --chrome <binary> [--curl-include <dir> --curl-lib <file> [--link <file>...]]
"use strict";
import { spawn } from 'node:child_process';
import { existsSync, mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { curlImpersonate } from '../engine/curl_impersonate.mjs';
import { hostExample } from '../engine/native_host.mjs';
import { objStore } from '../engine/obj_store.mjs';

const ROOT = join(dirname(fileURLToPath(import.meta.url)), '..');
const CAPTURE = join(ROOT, 'testing', 'wire_capture.mjs');
const PORT = 48460;

const args = { link: [] };
for (let i = 2; i < process.argv.length; i += 2) {
  const k = process.argv[i].replace(/^--/, ''), v = process.argv[i + 1];
  if (k === 'link') args.link.push(v); else args[k] = v;
}
if (!args.chrome || !args['curl-include'] !== !args['curl-lib']) {
  console.log('usage: node testing/wire_native.mjs --chrome <binary> [--curl-include <dir> --curl-lib <file> [--link <file>...]]');
  process.exit(2);
}
const store = objStore(join(ROOT, 'engine'));
if (!args['curl-include']) {
  const t = curlImpersonate(store);
  args['curl-include'] = t.include; args['curl-lib'] = t.lib; args.link.unshift(...t.libs);
}

// host/net's build.rs links what these name; cargo rebuilds the driver when any of them or a source moved.
const replayBinary = () => hostExample(ROOT, store, 'apiclient-net', 'net_send_replay', {
  APICLIENT_CURL_INCLUDE: args['curl-include'], APICLIENT_CURL_LIB: args['curl-lib'],
  APICLIENT_CURL_LIBS: args.link.join(' ') });

const run = (cmd, argv, opts = {}) => new Promise((resolve) => {
  const c = spawn(cmd, argv, { stdio: ['pipe', 'pipe', 'inherit'], ...opts });
  let out = '';
  c.stdout.on('data', (d) => { out += d; });
  c.on('exit', (code) => resolve({ code, out }));
  if (opts.input !== undefined) c.stdin.end(opts.input);
});

const bin = replayBinary();
const work = mkdtempSync(join(tmpdir(), 'wire-native-'));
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
const lines = [`endpoint\twire.test:${PORT}:127.0.0.1\t${join(work, 'c.pem')}`];
for (const r of requests) {
  const pseudo = Object.fromEntries(r.fields.filter(([n]) => n.startsWith(':')).map(([n, v]) => [n, v]));
  lines.push(`request\t${pseudo[':method']}\thttps://${pseudo[':authority']}${pseudo[':path']}\t${r.priority.weight}`);
  for (const [n, v] of r.fields) if (!n.startsWith(':')) lines.push(`header\t${n}\t${v}`);
  lines.push('send');
}
const replay = await run(bin, ['https://wire.test'], { input: lines.join('\n') + '\n',
                                                       env: { ...process.env, NO_PROXY: 'wire.test', no_proxy: 'wire.test' } });
server.kill('SIGTERM');
await new Promise((r) => server.on('exit', r));
process.stdout.write(replay.out);
const cmp = await run(process.execPath, [CAPTURE, '--compare', chromeLog, nativeLog]);
process.stdout.write(cmp.out);
rmSync(work, { recursive: true, force: true });
process.exit(replay.code === 0 ? 0 : 1);
