// A host whose windows have no screen, for a test that goes step by step: each step does acts of a --scripted-window script and waits for what the
// pages say by `/told?<words>` and for what the host says of its windows.
import { spawn } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { killsLate, report } from './host_session.mjs';

const nap = (ms) => new Promise((r) => setTimeout(r, ms));

/** Starts the host at `/` of a server that has `answer(pathname, res)` answer all but `/told`, with these further arguments. `name`: that of the server for the
    page. `isSolved`: with solvers. `isSeeded`: at that address, or else at none. `size`: of the first window as it opens, which a page may be loaded in
    before any act of the script. */
export async function scripted(program, answer, more = [], { isSolved = false, isSeeded = true, name = '127.0.0.1', size = [1400, 900] } = {}) {
  if (more.some((of) => of.startsWith('--window-size'))) throw new Error('the first of two sizes is the one that the host has: give it as `size`');
  const told = [], rows = [];
  const server = createServer((req, res) => {
    const { pathname, search } = new URL(req.url, 'http://a.test');
    if (pathname !== '/told') return answer(pathname, res);
    told.push(decodeURIComponent(search.slice(1)));
    return res.writeHead(204).end();
  });
  await new Promise((r) => server.listen(0, '127.0.0.1', r));
  const origin = `http://${name}:${server.address().port}`, profile = mkdtempSync(join(tmpdir(), 'scripted-windows-'));
  const env = Object.fromEntries(Object.entries(process.env).filter(([k]) => !/^https?_proxy$/i.test(k)));
  const host = spawn(program, ['--user-data-dir', profile, '--scripted-window', '-', `--window-size=${size}`, ...(isSolved ? [] : ['--disable-solver']), ...(isSeeded ? ['--seed', `${origin}/`] : []), ...more], { stdio: ['pipe', 'ignore', 'pipe'], env });
  let text = '', code = null, last = '';
  host.stdin.on('error', () => { /* it ended */ });
  host.stderr.on('data', (d) => {
    text += d;
    const lines = (last + d).split('\n');
    last = lines.pop();
    for (const line of lines) if (/^\[window( \d+)?\] @(OPENED|STANDS|CLOSED|RAISED|FRAMES|SAYS)/.test(line)) told.push(line);
  });
  const ended = new Promise((r) => host.on('close', (c, sig) => { code = sig ?? String(c); r(); }));
  /** The window as it is after these acts. */
  async function picture(acts) {
    const file = join(profile, 'picture.ppm');
    for (const act of [...acts, `picture ${file}`]) host.stdin.write(`${act}\n`);
    let bytes = null;
    for (const end = Date.now() + 10000; !bytes && Date.now() < end;) { await nap(100); try { bytes = readFileSync(file); } catch { /* not yet */ } }
    if (!bytes) return {};
    await nap(200);
    bytes = readFileSync(file);
    rmSync(file);
    const [, width, height] = /^P6 (\d+) (\d+) 255\n/.exec(bytes.subarray(0, 30).toString('latin1')).map(Number);
    return { width, height, pixels: bytes.subarray(bytes.length - width * height * 3) };
  }
  return {
    origin,
    /** Another start on the same profile, whose status it answers. */
    startsAgain: (...with_) => new Promise((r) => spawn(program, ['--user-data-dir', profile, '--scripted-window', '-', ...with_], { stdio: 'ignore', env }).on('close', r)),
    /** Does these acts and waits until each of `wanted` was told since then, and none of `never`. */
    async step(what, acts, wanted, never = []) {
      const from = told.length, own = () => told.slice(from), begun = Date.now();
      for (const act of acts) host.stdin.write(`${act}\n`);
      const holds = () => wanted.every((of) => own().includes(of));
      for (const end = Date.now() + 10000; !holds() && code === null && Date.now() < end;) await nap(50);
      const ms = Date.now() - begun;
      await nap(200);
      rows.push([what, holds() && !never.some((of) => own().includes(of)), `${ms} ms: ${own().join('; ')}`]);
    },
    /** The size of the window and its colours at these places. */
    async seen(what, acts, places, wanted) {
      const { width, height, pixels } = await picture([...acts, 'drawn']);
      if (!width) return rows.push([what, false, 'no picture came']);
      const found = [`${width}x${height}`, ...places.map(([x, y]) => pixels.subarray((y * width + x) * 3).subarray(0, 3).toString('hex'))].join(' ');
      return rows.push([what, found === wanted, `${found}, and it is to be ${wanted}`]);
    },
    /** What the window shows in this area of its own after these acts, to be compared. No `drawn` is over while an empty tab loads. */
    async area(acts, [left, top, right, bottom]) {
      const { width, pixels } = await picture(acts);
      if (!width) rows.push(['the window has a picture', false, 'none came']);
      const lines = Array.from({ length: width ? bottom - top : 0 }, (_, y) => pixels.subarray(((top + y) * width + left) * 3, ((top + y) * width + right) * 3));
      return Buffer.concat(lines).toString('hex');
    },
    /** All that was told so far. */
    told: () => told,
    holds(what, is, said = '') { rows.push([what, is, said]); },
    /** The script is over, by which the host ends. */
    async ends() {
      host.stdin.end();
      const kill = killsLate(host, 20000);
      await ended;
      clearTimeout(kill);
      server.close();
      rmSync(profile, { recursive: true, force: true });
      report(rows, { text, code });
    },
  };
}
