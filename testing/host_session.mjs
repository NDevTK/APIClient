// One session of the native host with no window, for a check that reads what its server was asked: apiclient-host from a fresh profile
// (testing/README.md) at `seed`, no name leaving the machine, ended as a person closes it once `done()` holds and what the check still
// waits for has had `after` milliseconds, or after `ms`. `line` is told each record of the host, by its name. What a check compares is the visit, so the host has no solver but where a
// check `solves`: what that asks a server for is testing/solving_sends_native.mjs's to look at. Answers what the host
// wrote, how it ended and whether `done` held.
"use strict";
import { spawn, spawnSync } from 'node:child_process';
import { mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

/** What a check ends with that cannot run here, which `notRun` says why. It is no pass. */
export const NOT_RUN = 3;
export function notRun(why) {
  console.log(`not run, because ${why}`);
  process.exit(NOT_RUN);
}

/** The arguments of a check: `{ host }` and what else it was given, or the usage line and exit status 2. */
export function hostArguments(name, needs, more = '') {
  const args = {};
  for (let i = 2; i < process.argv.length; i += 2) args[process.argv[i].replace(/^--/, '')] = process.argv[i + 1];
  if (args.host && !args.chrome && needs.includes('chrome')) notRun('it holds Chrome beside the browser, and none was given');
  if (needs.some((n) => !args[n])) {
    const words = needs.map((n) => `--${n} <${n === 'chrome' ? "Chrome's binary" : 'apiclient-host'}>`).join(' ');
    console.log(`usage: node testing/${name} ${words}${more}`);
    process.exit(2);
  }
  return args;
}

/** Ends a host that is still there in so many milliseconds, and says before where it stands: what it wrote from now on, and each of its threads where
 *  there is a debugger. The timer, for who sees it end. */
export function killsLate(host, ms) {
  let text = '';
  host.stderr.on('data', (d) => { text = (text + d).slice(-20000); });
  return setTimeout(() => {
    console.log(`  the host is there still after ${ms / 1000} s`);
    const stands = spawnSync('gdb', ['-p', String(host.pid), '-batch', '-ex', 'thread apply all bt 30'], { encoding: 'utf8', timeout: 60000, killSignal: 'SIGKILL' });
    console.log(`  it wrote last:\n${text.split('\n').slice(-50).join('\n')}\n${(stands.stdout ?? '').split('\n').filter((l) => /^(#|Thread)/.test(l)).join('\n')}`);
    host.kill('SIGKILL');
  }, ms);
}

export async function hostSession(args, seed, { done, after = 0, ms = 90000, prepare = () => {}, extra = [], solves = false, line = () => {}, profile: own }) {
  const profile = own ?? mkdtempSync(join(tmpdir(), 'host-session-'));
  prepare(profile);
  const env = Object.fromEntries(Object.entries(process.env).filter(([k]) => !/^https?_proxy$/i.test(k)));
  // Windows has no SIGTERM to ask by, and Node ends a process at once for it: the host is asked there as a scripted window is, by what it reads.
  const isAsked = process.platform === 'win32' && !extra.includes('--scripted-window'), window = isAsked ? ['--scripted-window', '-'] : [];
  const host = spawn(args.host, ['--user-data-dir', profile, '--host-resolver-rules', 'MAP * 127.0.0.1', ...(solves ? [] : ['--disable-solver']), ...extra, ...window, '--seed', seed], { stdio: [isAsked ? 'pipe' : 'ignore', 'pipe', 'pipe'], env });
  let text = '', code = null;
  host.stdin?.on('error', () => {}); // One that ended meanwhile reads nothing.
  host.stdout.on('data', (d) => { text += d; });
  let last = '';
  host.stderr.on('data', (d) => {
    text += d;
    const lines = (last + d).split('\n');
    last = lines.pop();
    for (const l of lines) {
      const record = /^\[host\] (@[A-Z]+) (\{.*)$/.exec(l);
      if (record) line(record[1], JSON.parse(record[2]));
    }
  });
  const ended = new Promise((r) => host.on('close', (c, sig) => { code = sig ?? String(c); r(); }));
  const nap = (t) => new Promise((r) => setTimeout(r, t));
  const until = Date.now() + ms;
  while (code === null && !done() && Date.now() < until) await nap(100);
  const held = done();
  for (const end = Date.now() + after; code === null && Date.now() < end;) await nap(100);
  if (code === null && isAsked) host.stdin.write('close\n');
  else if (code === null) host.kill('SIGTERM');
  const kill = killsLate(host, 60000);
  await ended;
  clearTimeout(kill);
  if (!own) rmSync(profile, { recursive: true, force: true });
  return { text, code, held };
}

/** Prints a check's rows, each [what, whether it holds, detail], and exits by them. */
export function report(rows, session) {
  if (session) rows.push(['the host ran to its end', session.code === '0', `status ${session.code}`]);
  for (const [what, ok, detail] of rows) console.log(`  ${ok ? 'PASS' : 'FAIL'} ${what} (${detail})`);
  if (session && !rows.every((r) => r[1])) console.log(`  its last line: ${session.text.trim().split('\n').pop().slice(0, 400)}`);
  process.exit(rows.every((r) => r[1]) ? 0 : 1);
}
