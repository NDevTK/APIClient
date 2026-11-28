// The native send's wire against real Chrome's: Chrome navigates to testing/wire_capture.mjs's endpoint, then
// testing/native/net_send_replay.c sends the same requests, in arrival order with the header lists Chrome sent, through
// host/net/net_send.c in one partition to a fresh endpoint on the same port, and the two captures are compared.
// The stack is libcurl-impersonate: by default the tree engine/curl_impersonate.mjs builds from pinned sources,
// or an include directory and a library that exports its curl_easy_* (with what it links) named on the line.
//
//   node testing/wire_native.mjs --chrome <binary> [--curl-include <dir> --curl-lib <file> [--link <file>...]]
"use strict";
import { execFileSync, spawn } from 'node:child_process';
import { createHash } from 'node:crypto';
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { curlImpersonate } from '../engine/curl_impersonate.mjs';
import { objStore } from '../engine/obj_store.mjs';

const ROOT = join(dirname(fileURLToPath(import.meta.url)), '..');
const NET = join(ROOT, 'host', 'net');
const SOURCES = [join(NET, 'net_send.c'), join(NET, 'chrome_wire.c'), join(ROOT, 'testing', 'native', 'net_send_replay.c')];
const CAPTURE = join(ROOT, 'testing', 'wire_capture.mjs');
const PORT = 48460;

const args = { link: [], after: [] };
for (let i = 2; i < process.argv.length; i += 2) {
  const k = process.argv[i].replace(/^--/, ''), v = process.argv[i + 1];
  if (k === 'link') args.link.push(v); else args[k] = v;
}
if (!args.chrome || !args['curl-include'] !== !args['curl-lib']) {
  console.log('usage: node testing/wire_native.mjs --chrome <binary> [--curl-include <dir> --curl-lib <file> [--link <file>...]]');
  process.exit(2);
}
if (!args['curl-include']) {
  const t = curlImpersonate(objStore(join(ROOT, 'engine')));
  // A static archive is searched once, so the libraries it needs follow it on the line.
  args['curl-include'] = t.include; args['curl-lib'] = t.lib; args.after.push(...t.libs);
}

function replayBinary() {
  const h = createHash('sha256');
  for (const f of [...SOURCES, join(NET, 'net_send.h'), join(NET, 'chrome_wire.h')]) h.update(f).update(readFileSync(f));
  h.update(readFileSync(join(ROOT, 'engine', 'host', 'check.h'))).update(args['curl-lib']).update(args.link.join())
    .update(args.after.join());
  const dir = join(ROOT, 'engine', '.work', 'wire-native');
  const bin = join(dir, 'net_send_replay-' + h.digest('hex').slice(0, 16));
  if (!existsSync(bin)) {
    mkdirSync(dir, { recursive: true });
    execFileSync('clang', ['-std=gnu11', '-O1', '-g', '-Wall', '-Wextra', '-Werror', '-I', NET, '-I', join(ROOT, 'engine', 'host'),
                           '-I', join(ROOT, 'engine', 'qjs'), '-I', args['curl-include'],
                           ...SOURCES, ...args.link, args['curl-lib'], ...args.after, '-lm', '-lpthread',
                           `-Wl,-rpath,${dirname(args['curl-lib'])}`, '-o', bin + '.tmp'], { stdio: 'inherit' });
    execFileSync('mv', [bin + '.tmp', bin]);
  }
  return bin;
}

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
