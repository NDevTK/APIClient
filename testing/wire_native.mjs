// The native send's wire against real Chrome's: Chrome navigates to testing/wire_capture.mjs's endpoint, then
// testing/native/net_send_replay.rs sends the same requests, in arrival order with the header lists Chrome sent,
// through the sandboxed network process (host/net_process, driven over apiclient-net's protocol) in one
// partition to a fresh endpoint on the same port, and the two captures are compared. The stack is
// libcurl-impersonate: by default the tree engine/curl_impersonate.mjs builds from pinned sources, from the store
// APICLIENT_OBJ_STORE names (this checkout's default store, where a miss builds it for hours, only with
// --build-stack 1); or an include directory and a static archive exporting its curl_easy_* (with the libraries it links, in link order) named on the line.
// Both binaries are built in the host-dev profile, debug assertions on.
//
//   node testing/wire_native.mjs --chrome <binary> [--build-stack 1]
//                                [--curl-include <dir> --curl-lib <file> [--link <file>...]]
"use strict";
import { spawn, spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { existsSync, mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { curlImpersonate } from '../engine/curl_impersonate.mjs';
import { hostBin, hostExample } from '../engine/native_host.mjs';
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
  console.log('usage: node testing/wire_native.mjs --chrome <binary> [--build-stack 1] [--curl-include <dir> --curl-lib <file> [--link <file>...]]');
  process.exit(2);
}
const store = objStore(join(ROOT, 'engine'));
if (!args['curl-include']) {
  // A miss builds the stack from source for hours, so this checkout's default store, which a fresh worktree
  // has empty, is used only when asked.
  if (!store.shared && args['build-stack'] !== '1') {
    console.log(`  REFUSED: the stack would come from this checkout's default store ${store.dir}, where a miss ` +
                'starts an hours-long build. Set APICLIENT_OBJ_STORE to the shared store, or pass --build-stack 1.');
    process.exit(2);
  }
  const t = curlImpersonate(store);
  args['curl-include'] = t.include; args['curl-lib'] = t.lib; args.link.unshift(...t.libs);
}

// host/net_process's build.rs links what these name; cargo rebuilds a binary when any of them or a source moved.
const processBin = hostBin(ROOT, store, 'apiclient-net-process', 'apiclient-net-process', {
  APICLIENT_CURL_INCLUDE: args['curl-include'], APICLIENT_CURL_LIB: args['curl-lib'], APICLIENT_CURL_LIBS: args.link.join(' ') });
const replayBin = hostExample(ROOT, store, 'apiclient-net', 'net_send_replay');

const run = (cmd, argv, opts = {}) => new Promise((resolve) => {
  const c = spawn(cmd, argv, { stdio: ['pipe', 'pipe', 'inherit'], ...opts });
  let out = '';
  c.stdout.on('data', (d) => { out += d; });
  c.on('exit', (code) => resolve({ code, out }));
  if (opts.input !== undefined) c.stdin.end(opts.input);
});

// The network process's sandbox, armed: once sealed it attempts an exec, which its OS's policy must end as the
// sandbox's policy kill, given the followed Chrome's root store as the packages carry it.
const work = mkdtempSync(join(tmpdir(), 'wire-native-'));
const roots = join(work, 'chrome-root-store.pem');
if ((await run(process.execPath, [join(ROOT, 'engine', 'chrome_root_store.mjs'), roots])).code !== 0) {
  console.log('  CONTROL FAILED: engine/chrome_root_store.mjs wrote no root store'); process.exit(2);
}
const control = await run(replayBin, ['--sandbox-control', processBin, roots]);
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
const lines = [`endpoint\twire.test:${PORT}:127.0.0.1`];
for (const r of requests) {
  const pseudo = Object.fromEntries(r.fields.filter(([n]) => n.startsWith(':')).map(([n, v]) => [n, v]));
  lines.push(`request\t${pseudo[':method']}\thttps://${pseudo[':authority']}${pseudo[':path']}\t${r.priority.weight}`);
  for (const [n, v] of r.fields) if (!n.startsWith(':')) lines.push(`header\t${n}\t${v}`);
  lines.push('send');
}
// Windows network isolation refuses an AppContainer every connection to this machine, and the endpoint is here,
// so for this run the network process's container (named as host/sandbox/src/windows/appcontainer.rs's
// package_sid names it, from the program's path) is exempted from loopback isolation, as Chromium's
// utility_sandbox_delegate_win.cc tells its testers to exempt its network service; the product exempts nothing.
// Needs an elevated shell, which a CI runner is.
const loopback = (op) => {
  const name = 'apiclient.net.' + createHash('sha256').update(Buffer.from(processBin, 'utf16le')).digest('hex').slice(0, 32);
  const r = spawnSync('CheckNetIsolation.exe', ['LoopbackExempt', op, '-n=' + name], { encoding: 'utf8' });
  if (r.status !== 0) {
    console.log(`  FAILED: CheckNetIsolation LoopbackExempt ${op} -n=${name} answered ${r.status}: ${r.stdout}${r.stderr}`);
    process.exit(2);
  }
};
if (process.platform === 'win32') loopback('-a');
const replay = await run(replayBin, [processBin, join(work, 'c.pem'), 'https://wire.test'], { input: lines.join('\n') + '\n',
                                                       env: { ...process.env, NO_PROXY: 'wire.test', no_proxy: 'wire.test' } });
if (process.platform === 'win32') loopback('-d');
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
