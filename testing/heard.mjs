/* Keeps what the visit of a page hears until the page rests, for `heard_renderer --again <file>`, which runs the same visit by itself and to the
 * instruction the same each time, as valgrind needs it to count what the main thread of a page costs.
 *
 *   cargo build --release -p apiclient-renderer-process --example heard_renderer
 *   node testing/heard.mjs <programs> target/release/examples/heard_renderer <file> <address> [<argument of the host>...]
 *   valgrind --tool=callgrind target/release/examples/heard_renderer --again <file>
 *
 * It takes the file out of the memory of a process, so on Linux alone. Which visit it is chance says, as long as a page loads; from then on every count is of
 * that one. A build that does the same in the same turns runs any file of an older one. */
import { execFileSync, spawn } from 'node:child_process';
import { copyFileSync, closeSync, mkdtempSync, openSync, readFileSync, readSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

const [programs, renderer, file, address, ...more] = process.argv.slice(2);
if (!address) {
  console.error('usage: node testing/heard.mjs <programs> <heard_renderer> <file> <address> [<argument of the host>...]');
  process.exit(2);
}
const NAME = 'apiclient-renderer-process', nap = (ms) => new Promise((r) => setTimeout(r, ms));
const dir = mkdtempSync(join(tmpdir(), 'heard-'));
for (const name of ['apiclient-host', 'apiclient-net-process']) copyFileSync(join(programs, name), join(dir, name));
copyFileSync(renderer, join(dir, NAME));

const args = ['--user-data-dir', join(dir, 'profile'), '--scripted-window', '-', '--disable-solver', '--window-size=1400,900', '--seed', address, ...more];
const host = spawn(join(dir, 'apiclient-host'), args, { stdio: ['pipe', 'ignore', 'inherit'] });
const ended = new Promise((r) => host.on('close', r));

const above = (pid) => { const said = readFileSync(`/proc/${pid}/stat`, 'latin1'); return Number(said.slice(said.lastIndexOf(')') + 2).split(' ')[1]); };
function isOurs(pid) {
  try {
    if (!readFileSync(`/proc/${pid}/cmdline`, 'latin1').startsWith(join(dir, NAME))) return false;
    for (let of = pid; of > 1; of = above(of)) if (of === host.pid) return true;
  } catch { /* it ended */ }
  return false;
}
/** How many milliseconds the main thread of a process ran. */
const ran = (pid) => { try { return Number(readFileSync(`/proc/${pid}/task/${pid}/schedstat`, 'latin1').split(' ')[0]) / 1e6; } catch { return 0; } };
/** That of our renderers which ran the most: the page's own, beside those of its frames and the browser's pages. */
function visit() {
  const all = readdirSync('/proc').filter((name) => /^\d+$/.test(name)).map(Number).filter(isOurs);
  return all.sort((a, b) => ran(b) - ran(a))[0];
}

function heard(pid) {
  const names = execFileSync('nm', ['-C', join(dir, NAME)], { maxBuffer: 1 << 28 }).toString();
  const base = BigInt(`0x${readFileSync(`/proc/${pid}/maps`, 'latin1').split('\n').find((line) => line.includes(NAME)).split('-')[0]}`);
  const place = (name) => base + BigInt(`0x${new RegExp(`^([0-9a-f]+) . heard_renderer::${name}$`, 'm').exec(names)[1]}`);
  const memory = openSync(`/proc/${pid}/mem`, 'r'), length = Buffer.alloc(8);
  readSync(memory, length, 0, 8, place('LENGTH'));
  const bytes = Buffer.alloc(Number(length.readBigUInt64LE())), from = place('HEARD');
  for (let at = 0; at < bytes.length;) at += readSync(memory, bytes, at, bytes.length - at, from + BigInt(at));
  closeSync(memory);
  return bytes;
}

// The page rests once its main thread ran for less than a sixteenth of each of four seconds.
let pid = 0, last = 0, quiet = 0, seconds = 0;
while (quiet < 4 && host.exitCode === null) {
  await nap(1000);
  seconds++;
  pid = visit() ?? 0;
  const now = pid ? ran(pid) : 0;
  quiet = now > 0 && now - last < 60 ? quiet + 1 : 0;
  last = now;
}
if (host.exitCode === null) {
  const bytes = heard(pid);
  writeFileSync(file, bytes);
  console.log(`${bytes.length} bytes, of a main thread that ran for ${Math.round(last)} ms and rests since second ${seconds - quiet}`);
  host.stdin.write('close\n');
}
await ended;
rmSync(dir, { recursive: true, force: true });
