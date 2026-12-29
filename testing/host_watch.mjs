// Where a test of the window stands, for one that does not come to its end: window_tests.mjs loads this before each test and asks it once the time of that
// is over. It has the last acts that each host was given and the last lines that it wrote, whatever the test itself says, and when. A test whose whole
// script is given at once has the host say each step as that begins: `says <word>`.
"use strict";
import child_process from 'node:child_process';
import { writeSync } from 'node:fs';
import { syncBuiltinESMExports } from 'node:module';

const KEPT = 25, hosts = [], spawn = child_process.spawn;
const ago = (at) => (at ? `${Math.round((Date.now() - at) / 1000)} s ago` : 'never');
/** The last lines of what comes piece by piece. */
function last() {
  const of = { at: 0, text: '', has(more) { of.at = Date.now(); of.text = (of.text + more).slice(-20000); }, lines: () => of.text.trim().split('\n').slice(-KEPT).map((line) => `    ${line.slice(0, 300)}`) };
  return of;
}

child_process.spawn = (program, ...more) => {
  const child = spawn(program, ...more);
  if (!/apiclient-host(\.exe)?$/.test(program)) return child;
  const of = { child, began: Date.now(), acts: last(), wrote: last() };
  hosts.push(of);
  child.stderr?.on('data', (piece) => of.wrote.has(piece));
  if (child.stdin) {
    const write = child.stdin.write.bind(child.stdin);
    child.stdin.write = (acts, ...rest) => { of.acts.has(acts); return write(acts, ...rest); };
  }
  return child;
};
syncBuiltinESMExports();

process.on('message', () => {
  const says = hosts.flatMap(({ child, began, acts, wrote }) => {
    const code = child.signalCode ?? child.exitCode;
    if (code !== null) return [`  a host of ${ago(began)} ended with ${code}`];
    return [`  a host of ${ago(began)} is there. It was told ${ago(acts.at)}:`, ...acts.lines(), `  and it wrote ${ago(wrote.at)}:`, ...wrote.lines()];
  });
  writeSync(1, `${says.join('\n') || '  it began no host'}\n`);
  // The test ends next, and no host stays behind it.
  for (const { child } of hosts) child.kill('SIGKILL');
});
// Nobody is waited for by this.
process.channel?.unref();
