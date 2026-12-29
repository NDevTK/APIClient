// The host's window with a page and the solver panel, for scripts that find what is in the panel by its colours: a button that is meant first is
// blue, and a field that can be written in has a ground of its own (host/src/panel_page/panel.html).
import { spawn } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { killsLate } from './host_session.mjs';

export const BLUE = 0x1a73e8, FIELD = 0xedf1f7, CHECKED = 0xfef3d6;
export const nap = (time) => new Promise((r) => setTimeout(r, time));
export const until = async (done, time = 15000) => { let found; for (const end = Date.now() + time; !(found = await done()) && Date.now() < end;) await nap(50); return found; };

/** A window of 1400 by 900 pixels at this address of this machine, which can reach nothing else. */
export function panelWindow(program, address) {
  const profile = mkdtempSync(join(tmpdir(), 'window-'));
  const env = Object.fromEntries(Object.entries(process.env).filter(([k]) => !/^https?_proxy$/i.test(k)));
  const host = spawn(program, ['--user-data-dir', profile, '--host-resolver-rules', 'MAP * 127.0.0.1', '--scripted-window', '-', '--seed', address], { env, stdio: ['pipe', 'ignore', 'pipe'] });
  let text = '', taken = 0;
  host.stderr.on('data', (part) => { text += part; });
  const ended = new Promise((r) => host.on('close', r));
  const put = (...lines) => lines.forEach((line) => host.stdin.write(`${line}\n`));
  put('resize 1400 900');
  /** The window's picture as it is now. */
  async function picture() {
    const file = join(profile, `${++taken}.ppm`);
    put(`picture ${file}`);
    const read = () => { try { const of = readFileSync(file); return of.length === 1400 * 900 * 3 + 16 ? of.subarray(16) : null; } catch { return null; } };
    const found = await until(read);
    rmSync(file, { force: true });
    return found;
  }
  /** The middle of each run of one colour in the panel that is so wide at least, from the top on, one for all rows of pixels that it goes through. */
  async function places(color, least, [left, top, right, bottom] = [762, 124, 1384, 900]) {
    const pixels = await picture(), all = [];
    for (let y = top; y < bottom; y++) {
      for (let x = left, from = left; x <= right; x++) {
        const at = 3 * (1400 * y + x);
        if (x < right && (pixels[at] << 16 | pixels[at + 1] << 8 | pixels[at + 2]) === color) continue;
        if (x - from >= least && !all.some((of) => from < of.right && x > of.left && y - of.bottom < 12 && (of.bottom = y))) all.push({ left: from, right: x, top: y, bottom: y });
        from = x + 1;
      }
    }
    // The edge of a button is a line.
    return all.filter((of) => of.bottom - of.top > 6).map((of) => [Math.round((of.left + of.right) / 2), Math.round((of.top + of.bottom) / 2)]);
  }
  /** Whether nothing dark stands in this part of the panel. */
  async function isBare([left, top, right, bottom]) {
    const pixels = await picture();
    for (let y = top; y < bottom; y++) for (let x = left; x < right; x++) if (pixels[3 * (1400 * y + x)] < 200) return false;
    return true;
  }
  return {
    put, picture, places, isBare,
    text: () => text,
    click: ([x, y]) => put(`move ${x} ${y}`, 'press', 'release'),
    first: (...of) => until(async () => (await places(...of))[0]),
    /** The window is closed. The panic that a process of the host ended with, if one did. */
    async close() {
      put('close');
      const stop = killsLate(host, 10000);
      await ended;
      clearTimeout(stop);
      rmSync(profile, { recursive: true, force: true });
      return /panicked at[^\n]*/.exec(text)?.[0];
    },
  };
}
