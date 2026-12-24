// One session of the native host with no window, for a check that reads what its server was asked: apiclient-host from a fresh profile
// (testing/README.md) at `seed`, no name leaving the machine, ended as a person closes it once `done()` holds and what the check still
// waits for has had `after` milliseconds, or after `ms`. Answers what the host wrote, how it ended and whether `done` held.
"use strict";
import { spawn } from 'node:child_process';
import { mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';

/** The arguments of a check: `{ host, engine }` and what else it was given, or the usage line and exit status 2. */
export function hostArguments(name, needs, more = '') {
  const args = {};
  for (let i = 2; i < process.argv.length; i += 2) args[process.argv[i].replace(/^--/, '')] = process.argv[i + 1];
  if (needs.some((n) => !args[n]) || !(args.engine || args['engine-native'])) {
    const words = needs.map((n) => `--${n} <${n === 'chrome' ? "Chrome's binary" : 'apiclient-host'}>`).join(' ');
    console.log(`usage: node testing/${name} ${words} (--engine <qjs.cwasm> | --engine-native <qjs-native-none>)${more}`);
    process.exit(2);
  }
  return args;
}

export async function hostSession(args, seed, { done, after = 0, ms = 90000, prepare = () => {}, extra = [] }) {
  const profile = mkdtempSync(join(tmpdir(), 'host-session-'));
  prepare(profile);
  const env = Object.fromEntries(Object.entries(process.env).filter(([k]) => !/^https?_proxy$/i.test(k)));
  const engine = args.engine ? ['--engine', args.engine] : ['--engine-native', args['engine-native']];
  const host = spawn(args.host, [...engine, '--net-process', join(dirname(args.host), 'apiclient-net-process'), '--user-data-dir', profile,
                                 '--host-resolver-rules', 'MAP * 127.0.0.1', ...extra, '--seed', seed], { stdio: ['ignore', 'pipe', 'pipe'], env });
  let text = '', code = null;
  host.stdout.on('data', (d) => { text += d; });
  host.stderr.on('data', (d) => { text += d; });
  const ended = new Promise((r) => host.on('close', (c, sig) => { code = sig ?? String(c); r(); }));
  const nap = (t) => new Promise((r) => setTimeout(r, t));
  const until = Date.now() + ms;
  while (code === null && !done() && Date.now() < until) await nap(100);
  const held = done();
  for (const end = Date.now() + after; code === null && Date.now() < end;) await nap(100);
  if (code === null) host.kill('SIGTERM');
  const kill = setTimeout(() => host.kill('SIGKILL'), 60000);
  await ended;
  clearTimeout(kill);
  rmSync(profile, { recursive: true, force: true });
  return { text, code, held };
}

/** Prints a check's rows, each [what, whether it holds, detail], and exits by them. */
export function report(rows, session) {
  if (session) rows.push(['the host ran to its end', session.code === '0', `status ${session.code}`]);
  for (const [what, ok, detail] of rows) console.log(`  ${ok ? 'PASS' : 'FAIL'} ${what} (${detail})`);
  if (session && !rows.every((r) => r[1])) console.log(`  its last line: ${session.text.trim().split('\n').pop().slice(0, 400)}`);
  process.exit(rows.every((r) => r[1]) ? 0 : 1);
}
