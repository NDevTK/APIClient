// Real Chrome as the wire oracles run it: headed from a fresh profile, because headless Chrome's requests differ
// from the ones a person's Chrome sends (its `User-Agent` names HeadlessChrome, and it sends `Accept-Language`
// among the client hints where headed Chrome's URLRequestHttpJob appends it after `Accept-Encoding`). On Linux it
// runs under Xvfb; elsewhere on the session's own display. Chrome for Testing is built with
// FIELDTRIAL_TESTING_ENABLED and so runs testing/variations/fieldtrial_testing_config.json's experiments, which a
// person's Chrome does not run by default; --disable-field-trial-config leaves every feature at its default state.
// Each launch prints, to stderr, the managed policies the binary reads, since a policy file changes the wire.
"use strict";
import { spawn, spawnSync } from 'node:child_process';
import { existsSync, mkdtempSync, readdirSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

const GUARDS = '--guards';

// The managed policies a Linux Chrome binary reads: a policy file there changes the wire (EncryptedClientHelloEnabled
// false drops ECH GREASE from every ClientHello, AuthSchemes changes the schemes a 401 can answer with), so a
// reading names what its Chrome ran under. The directory is the kPolicyPath the binary's branding compiled in
// (components/policy/core/common/policy_paths.cc: Google Chrome, Chrome for Testing or Chromium). Answers
// { dir, files: [[name, text]], policies }, where policies holds each policy's value; elsewhere than Linux, null.
export function managedPolicies(chrome) {
  if (process.platform !== 'linux') return null;
  const binary = readFileSync(chrome);
  const dirs = ['/etc/opt/chrome_for_testing/policies', '/etc/opt/chrome/policies', '/etc/chromium/policies']
    .filter((d) => binary.includes(d));
  if (dirs.length !== 1) throw new Error(`${chrome} names ${dirs.length} known policy directories: ${dirs}`);
  const dir = join(dirs[0], 'managed');
  const names = existsSync(dir) ? readdirSync(dir).filter((f) => f.endsWith('.json')).sort() : [];
  const files = names.map((f) => [f, readFileSync(join(dir, f), 'utf8')]);
  const policies = {};
  for (const [f, text] of files) {
    for (const [k, v] of Object.entries(JSON.parse(text))) {
      // Two files setting one policy apart are a conflict Chrome resolves by its own precedence, which this
      // reader does not model.
      if (k in policies && JSON.stringify(policies[k]) !== JSON.stringify(v)) throw new Error(`${f} sets ${k} unlike an earlier file`);
      policies[k] = v;
    }
  }
  return { dir, files, policies };
}

// Prints managedPolicies(chrome) to stderr.
export function reportManagedPolicies(chrome) {
  const m = managedPolicies(chrome);
  if (!m) return;
  console.error(`[chrome_launch] Chrome's managed policies (${m.dir}): ${m.files.length ? '' : 'none'}`);
  for (const [f, text] of m.files) console.error(`[chrome_launch]   ${f}: ${text.trim().slice(0, 300)}`);
}

// Watches a launched Chrome for `wait` milliseconds from its first sign of work (`started()` true), so a runner's
// first launch, which can outlast a watch counted from the launch, takes none of it. Answers how long after the call
// the sign came, or null where none came within `startWait`.
export async function watchFromStart(started, wait, startWait = 120000) {
  const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
  const launched = Date.now();
  while (!started()) {
    if (Date.now() - launched >= startWait) return null;
    await sleep(200);
  }
  const took = Date.now() - launched;
  await sleep(wait);
  return took;
}

// The browser process of the Chrome that was spawned as this: that itself, or under Linux's xvfb-run its child without
// a --type switch, which every other Chrome process has.
function browserPid(spawned, profile) {
  if (process.platform !== 'linux') return spawned;
  const rows = spawnSync('ps', ['-o', 'pid=,args=', '--ppid', String(spawned)], { encoding: 'utf8' }).stdout.split('\n');
  const browsers = rows.filter((l) => l.includes(`--user-data-dir=${profile}`) && !l.includes(' --type='));
  if (browsers.length !== 1) throw new Error(`xvfb-run ${spawned} runs ${browsers.length} browser processes: ${rows}`);
  return parseInt(browsers[0], 10);
}

// Takes the directory of a Chrome away that ended. Its other processes may write there a moment longer, and rmSync looks into a directory once.
export async function removeProfile(dir) {
  for (let tries = 0; ; tries++) {
    try { return rmSync(dir, { recursive: true, force: true }); } catch (e) { if (tries === 40) throw e; }
    await new Promise((r) => setTimeout(r, 250));
  }
}

const isWindows = process.platform === 'win32';

// Ends a Chrome that `spawned` started, and takes its profile away once none of its processes is left. Only the browser process is signalled, and it
// ends the others: a browser that outlives its network process starts another, whose StartNetLog opens the
// --log-net-log file with FLAG_CREATE_ALWAYS and so empties it (content/browser/network_service_instance_impl.cc).
async function ends(spawned, profile) {
  if (isWindows) {
    const k = spawnSync('taskkill', ['/PID', String(spawned), '/F'], { encoding: 'utf8' });
    if (k.status !== 0) throw new Error('taskkill of Chrome ' + spawned + ' failed: ' + k.stdout + k.stderr);
  } else process.kill(browserPid(spawned, profile), 'SIGTERM');
  await gone(spawned);
  // Windows releases a killed process's files shortly after it ends.
  await removeProfile(profile);
}

// Resolves once what was spawned is no more: elsewhere than on Windows with its group, which outlives its leader while Chrome's own processes exit.
async function gone(spawned) {
  const alive = () => { try { process.kill(isWindows ? spawned : -spawned, 0); return true; } catch { return false; } };
  while (alive()) await new Promise((r) => setTimeout(r, 200));
}

// This file as a program, beside each Chrome: its standard input ends with the one who started that, however it ends. Where the profile is still there by then, nobody
// ended Chrome.
if (process.argv[1] === fileURLToPath(import.meta.url) && process.argv[2] === GUARDS) {
  const [spawned, profile] = [Number(process.argv[3]), process.argv[4]];
  for await (const _ of process.stdin);
  if (existsSync(profile)) {
    try { await ends(spawned, profile); } catch {
      // It had not begun, or the browser process ended by itself.
      if (!isWindows) try { process.kill(-spawned, 'SIGTERM'); } catch { /* none of it is left */ }
      await gone(spawned);
      await removeProfile(profile);
    }
  }
}

// Starts `chrome` on `url` with the caller's `flags` after the common ones, and answers `pid()`, its browser process, and `stop()`, which ends
// Chrome and removes the profile. A program that ends without that, or is ended, leaves no Chrome behind.
export function launchChrome(chrome, url, flags = []) {
  reportManagedPolicies(chrome);
  const profile = mkdtempSync(join(tmpdir(), 'chrome-launch-profile-'));
  const argv = [`--user-data-dir=${profile}`, '--no-sandbox', '--no-first-run', '--disable-field-trial-config',
                '--no-default-browser-check', '--disable-background-networking', '--disable-component-update',
                '--disable-sync', ...flags, url];
  const child = process.platform === 'linux'
    ? spawn('xvfb-run', ['-a', chrome, ...argv], { detached: true, stdio: 'ignore' })
    : spawn(chrome, argv, { detached: !isWindows, stdio: 'ignore' });
  const guard = spawn(process.execPath, [fileURLToPath(import.meta.url), GUARDS, String(child.pid), profile], { detached: true, stdio: ['pipe', 'ignore', 'ignore'], windowsHide: true });
  guard.unref();
  guard.stdin.unref();
  const stop = async () => {
    await ends(child.pid, profile);
    guard.stdin.end();
  };
  return { stop, pid: () => browserPid(child.pid, profile) };
}
