// The screen of the machine locks, by the system's own call, while a site that the person put behind a password is open in the real window: it locks too,
// and the processes of its page end. That the scripted window says the same is a row of window_locks_native.mjs. Behind this the desktop is nobody's, so
// window_tests.mjs runs it last and alone. The systems whose lock the window hears of are those of windows_frame.rs.
//
//   node testing/window_away_native.mjs --host <apiclient-host>
"use strict";
import { spawn, spawnSync } from 'node:child_process';
import { mkdtempSync, rmSync } from 'node:fs';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { hostArguments, killsLate, notRun, report } from './host_session.mjs';
import { MIDDLE, click, type } from './window_places.mjs';
import { desktop, pointerOf } from './windows_pointer.mjs';

const args = hostArguments('window_away_native.mjs', ['host']);
if (process.platform !== 'win32') notRun('the window hears of a locked screen on Windows alone');
if (!process.env.GITHUB_ACTIONS && !args.locks) notRun('it locks the screen of this machine: --locks yes has it do so');

const nap = (ms) => new Promise((r) => setTimeout(r, ms));
const until = async (is, ms = 20000) => { for (const end = Date.now() + ms; !is() && Date.now() < end;) await nap(50); return is(); };
const rows = [], holds = (what, is, more = '') => rows.push([what, is, more]);
let asked = 0;
const server = createServer((req, res) => { asked += Number(req.url === '/'); res.writeHead(200, { 'content-type': 'text/html', 'cache-control': 'no-store' }).end('<!doctype html><title>open</title>'); });
await new Promise((r) => server.listen(0, '127.0.0.1', r));
const seed = `http://bank.localhost:${server.address().port}/`, profile = mkdtempSync(join(tmpdir(), 'window-away-'));
const env = Object.fromEntries(Object.entries(process.env).filter(([k]) => !/^https?_proxy$/i.test(k)));

function starts(...more) {
  const host = spawn(args.host, ['--user-data-dir', profile, '--host-resolver-rules', 'MAP * 127.0.0.1', '--window-size=1000,700', '--seed', seed, ...more], { stdio: ['pipe', 'ignore', 'pipe'], env });
  let text = '';
  host.stdin.on('error', () => { /* it ended, which `close` reads */ });
  host.stderr.on('data', (d) => { text += d; });
  const ended = new Promise((r) => host.on('close', (code, signal) => r({ code: signal ?? String(code), text })));
  const says = (what) => until(() => text.includes(what));
  return { host, says, text: () => text, async ends(how) { how(); const kill = killsLate(host, 20000), of = await ended; clearTimeout(kill); return of; } };
}

const ENTER = 'key Enter Enter 13';
const scripted = starts('--scripted-window', '-');
await until(() => asked > 0);
scripted.host.stdin.write(['wait 900', ...click(137, MIDDLE), 'wait 900', 'key ArrowDown ArrowDown 40', 'key ArrowDown ArrowDown 40', 'key \\s Space 32 \\s', 'wait 900', ...[type('open')].flat(), 'key Tab Tab 9', ...[type('open')].flat(), ENTER, ''].join('\n'));
holds('the site is behind a password', await scripted.says('@PASSWORD'));
await nap(1500);
await scripted.ends(() => scripted.host.stdin.end('close\n'));

const leaves = await desktop();
asked = 0;
const real = starts('--window');
await real.says('@ISOLATED');
const hand = await pointerOf(real.host.pid).catch((why) => {
  console.log(`${why.message}\nthe host, which ended with ${real.host.exitCode ?? 'nothing yet'}, wrote:\n${real.text().split('\n').slice(-60).map((line) => line.slice(0, 300)).join('\n')}`);
  process.exit(1);
});
/* By X11's codes. */
const presses = async (...codes) => { for (const code of codes) { await hand.key(code, true); await hand.key(code, false); await nap(50); } };
const O = 32, P = 33, E = 26, N = 57, TAB = 23, RETURN = 36;
/* Another program leads to a site that is isolated, and the person goes there: Enter alone does nothing in that box. */
await nap(1500);
await presses(TAB, RETURN);
holds('the real window asks for the password', await real.says('@LOCKED') && asked === 0);
await nap(1500);
await presses(O, P, E, N, RETURN);
holds('and opens the site by it', await until(() => asked > 0), `asked ${asked} times`);
await nap(3000);
holds('it stays open while the person is there', !real.text().includes('@LOCKS'));
const pids = [...real.text().matchAll(/@RENDERER \{"isVisit":\w+,"pids":\[([\d,]+)\],"url":"([^"]*)"/g)].filter(([, , url]) => url.startsWith(seed)).flatMap(([, all]) => all.split(',').map(Number));
const alive = () => pids.filter((pid) => { try { process.kill(pid, 0); return true; } catch { return false; } });
const { status, stderr } = spawnSync('powershell', ['-NoProfile', '-Command', `Add-Type -Name Own -Namespace Desk -MemberDefinition '[DllImport("user32.dll", SetLastError = true)] public static extern bool LockWorkStation();'; if (-not [Desk.Own]::LockWorkStation()) { exit 1 }`], { encoding: 'utf8' });
holds("the system takes the call to lock the screen", status === 0, `status ${status} ${stderr}`);
const began = Date.now(), locks = await real.says('@LOCKS');
holds('the site locks with it', locks, `after ${Date.now() - began} ms`);
holds('and the processes of its page are gone', pids.length > 0 && await until(() => !alive().length), `${alive().length} of ${pids.length} are there`);
hand.close();
const last = await real.ends(() => spawnSync('taskkill', ['/PID', String(real.host.pid)]));
leaves();
server.close();
server.closeAllConnections();
rmSync(profile, { recursive: true, force: true });
report(rows, last);
