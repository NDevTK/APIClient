// The network stack's ClientHello against real Chrome's: testing/native/client_hello_send.rs writes hellos from
// apiclient-net-stack's builder to a fresh testing/wire_capture.mjs endpoint, and their structure is compared with
// Chrome's hellos (wire_capture --compare-hellos: extensions as a set, random fields by kind, and whether the
// order is permuted per connection). Chrome's side is either a navigation captured now or a capture file, such as
// a host-matrix measure job's artifact. `--ech 0` mirrors a Chrome whose managed EncryptedClientHelloEnabled
// policy is false; it is stated beside the reading.
//
//   node testing/wire_hello.mjs (--chrome <binary> | --chrome-log <capture.jsonl>) [--ech 0|1] [--count <n>]
"use strict";
import { spawn } from 'node:child_process';
import { copyFileSync, existsSync, mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { hostExample } from '../engine/native_host.mjs';
import { objStore } from '../engine/obj_store.mjs';

const ROOT = join(dirname(fileURLToPath(import.meta.url)), '..');
const CAPTURE = join(ROOT, 'testing', 'wire_capture.mjs');
const PORT = 48461;

const args = { ech: '1', count: '8' };
for (let i = 2; i < process.argv.length; i += 2) args[process.argv[i].replace(/^--/, '')] = process.argv[i + 1];
if (!args.chrome === !args['chrome-log']) {
  console.log('usage: node testing/wire_hello.mjs (--chrome <binary> | --chrome-log <capture.jsonl>) [--ech 0|1] [--count <n>]');
  process.exit(2);
}

const run = (cmd, argv) => new Promise((resolve) => {
  const c = spawn(cmd, argv, { stdio: ['ignore', 'pipe', 'inherit'] });
  let out = '';
  c.stdout.on('data', (d) => { out += d; });
  c.on('exit', (code) => resolve({ code, out }));
});

const sender = hostExample(ROOT, objStore(join(ROOT, 'engine')), 'apiclient-net-stack', 'client_hello_send');
const work = mkdtempSync(join(tmpdir(), 'wire-hello-'));
const chromeLog = join(work, 'chrome.jsonl'), nativeLog = join(work, 'native.jsonl');
if (args.chrome) await run(process.execPath, [CAPTURE, '--chrome', args.chrome, chromeLog, String(PORT)]);
else copyFileSync(args['chrome-log'], chromeLog);
if (!existsSync(chromeLog)) { console.log('  CONTROL FAILED: no Chrome hello was captured'); process.exit(2); }

const server = spawn(process.execPath, [CAPTURE, String(PORT), nativeLog], { stdio: 'inherit' });
await new Promise((r) => setTimeout(r, 1500));
const sent = await run(sender, [String(PORT), 'wire.test', args.count, args.ech]);
process.stdout.write(sent.out);
server.kill('SIGTERM');
await new Promise((r) => server.on('exit', r));
const cmp = await run(process.execPath, [CAPTURE, '--compare-hellos', chromeLog, nativeLog]);
process.stdout.write(cmp.out);
rmSync(work, { recursive: true, force: true });
if (sent.code !== 0) console.log('  FAILED: the hello sender ended with status ' + sent.code);
if (cmp.code !== 0) console.log('  FAILED: the comparison did not complete (status ' + cmp.code + ')');
process.exit(sent.code === 0 && cmp.code === 0 ? 0 : 1);
