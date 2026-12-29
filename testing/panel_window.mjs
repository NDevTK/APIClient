// The host's window with a page and the solver panel, for scripts that find what is in the panel by its colours: a button that is meant first is
// blue, and a field that can be written in has a ground of its own (host/src/panel_page/panel.html).
import { spawn, spawnSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { crc32, deflateSync } from 'node:zlib';
import { killsLate } from './host_session.mjs';

export const BLUE = 0x1a73e8, FIELD = 0xedf1f7, UNSENT = 0xeceff3;
export const nap = (time) => new Promise((r) => setTimeout(r, time));
export const until = async (done, time = 15000) => { let found; for (const end = Date.now() + time; !(found = await done()) && Date.now() < end;) await nap(50); return found; };

/** A window of 1400 by 900 pixels at this address of this machine, which can reach nothing else, with these further arguments. A profile that is given
 *  stays when it closes. */
export function panelWindow(program, address, more = [], kept = null) {
  const profile = kept ?? mkdtempSync(join(tmpdir(), 'window-'));
  const env = Object.fromEntries(Object.entries(process.env).filter(([k]) => !/^https?_proxy$/i.test(k)));
  const host = spawn(program, ['--user-data-dir', profile, '--host-resolver-rules', 'MAP * 127.0.0.1', ...more, '--scripted-window', '-', '--seed', address], { env, stdio: ['pipe', 'ignore', 'pipe'] });
  let text = '', taken = 0;
  const born = Date.now(), log = []; const notes = (what) => log.push(`${Date.now() - born} ${what}`.slice(0, 260));
  host.stderr.on('data', (part) => { text += part; String(part).trim().split('\n').forEach((l) => notes('< ' + l)); });
  const ended = new Promise((r) => host.on('close', r));
  const put = (...lines) => lines.forEach((line) => { notes('> ' + line); host.stdin.write(`${line}\n`); });
  put('resize 1400 900');
  /** The window's picture as it is now. */
  async function picture() {
    const file = join(profile, `${++taken}.ppm`);
    put(`picture ${file}`);
    const read = () => { try { const of = readFileSync(file); return of.length === 1400 * 900 * 3 + 16 ? of.subarray(16) : null; } catch { return null; } };
    const late = setTimeout(() => { const r = spawnSync('C:/Program Files (x86)/Windows Kits/10/Debuggers/x64/cdb.exe', ['-p', String(host.pid), '-c', '~*k 40;qd'], { encoding: 'utf8', timeout: 60000 }); notes('STACKS ' + (r.error ?? '')); log.push(...(r.stdout ?? '').split('\n').slice(-400)); }, 8000);
    const found = await until(read); clearTimeout(late);
    rmSync(file, { force: true });
    notes(found ? 'picture there' : 'NO PICTURE');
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
  /** What a red step has to show in a log: the panel as a PNG of few colours in base64, and what the host said last beside its records. */
  async function shows() {
    const pixels = await picture(), [left, top, width, height] = [762, 40, 622, 850], own = new Map(), rows = [];
    for (let y = top; y < top + height; y++) {
      const row = Buffer.alloc(width + 1);
      for (let x = 0; x < width; x++) {
        const at = 3 * (1400 * y + left + x), color = [0, 1, 2].map((i) => pixels[at + i] & 0xf8), key = color.join();
        if (!own.has(key)) own.set(key, own.size);
        row[x + 1] = own.get(key);
      }
      rows.push(row);
    }
    const chunk = (kind, of) => {
      const body = Buffer.concat([Buffer.from(kind), of]), [length, sum] = [Buffer.alloc(4), Buffer.alloc(4)];
      length.writeUInt32BE(of.length); sum.writeUInt32BE(crc32(body));
      return Buffer.concat([length, body, sum]);
    };
    const head = Buffer.alloc(13);
    head.writeUInt32BE(width, 0); head.writeUInt32BE(height, 4); head.set([8, 3], 8);
    const colors = Buffer.from([...own.keys()].flatMap((key) => key.split(',').map((of) => of * 255 / 0xf8)));
    const png = [Buffer.from('89504e470d0a1a0a', 'hex'), chunk('IHDR', head), chunk('PLTE', colors), chunk('IDAT', deflateSync(Buffer.concat(rows), { level: 9 })), chunk('IEND', Buffer.alloc(0))];
    const said = text.split('\n').filter((line) => line && !line.includes('@RECORD')).slice(-12).map((line) => `HOST ${line.slice(0, 400)}`);
    return [...said, ...Buffer.concat(png).toString('base64').match(/.{1,980}/g).map((of) => `PNG ${of}`)].join('\n');
  }
  return {
    log, notes, put, picture, places, isBare, shows,
    text: () => text,
    click: ([x, y]) => put(`move ${x} ${y}`, 'press', 'release'),
    first: (...of) => until(async () => (await places(...of))[0]),
    /** The window is closed. The panic that a process of the host ended with, if one did. */
    async close() {
      put('close');
      const stop = killsLate(host, 10000);
      await ended;
      clearTimeout(stop);
      if (!kept) rmSync(profile, { recursive: true, force: true });
      return /panicked at[^\n]*/.exec(text)?.[0];
    },
  };
}
