/* The fixture program's disk tier on the WASM host (engine/smoke_pre.js), `Module.spillStore` in
   solver/spill_js.h's contract, kept as the native host's is (host/engine/src/spill_store.rs): one file per entry
   in a directory of its own under TMPDIR, removed when this process exits, each entry named by a key this store
   mints, so the instance can name only its own. `APICLIENT_SPILL_MAX_BYTES`, when set, is the share its live
   entries may take, the native fixture's (test_forced.c's TF_SPILL) on the same variable; a write past it, or
   one the disk refuses, answers null, the disk's floor. A read or drop of a key or range it does not hold is the
   engine's request, refused (null, or nothing dropped) rather than asserted on. */

import { mkdtempSync, openSync, readSync, closeSync, rmSync, unlinkSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

function shareOf(env) {
  if (env === undefined) return null;
  const n = Number(env);
  if (!(Number.isSafeInteger(n) && n > 0)) throw new Error('APICLIENT_SPILL_MAX_BYTES takes a positive count of bytes');
  return n;
}

export async function fixtureSpillStore() {
  const max = shareOf(process.env.APICLIENT_SPILL_MAX_BYTES);
  const dir = mkdtempSync(join(process.env.TMPDIR || tmpdir(), `apiclient-spill-${process.pid}-`));
  process.on('exit', () => rmSync(dir, { recursive: true, force: true }));
  const sizes = new Map();
  const path = (k) => join(dir, k.toString(16).padStart(16, '0'));
  let next = 1, live = 0;
  return {
    write: async (parts) => {
      const n = parts.reduce((s, p) => s + p.length, 0);
      if (max !== null && live + n > max) return null;
      const k = next++;
      try { writeFileSync(path(k), Buffer.concat(parts.map((p) => Buffer.from(p.buffer, p.byteOffset, p.length)))); }
      catch (e) { if (e.code === 'ENOSPC' || e.code === 'EDQUOT') return null; throw e; }
      sizes.set(k, n);
      live += n;
      return k;
    },
    read: async (key, off, len) => {
      const size = sizes.get(key);
      if (size === undefined || !(Number.isSafeInteger(off) && Number.isSafeInteger(len) && off >= 0 && len >= 0 &&
                                  off + len <= size)) return null;
      const out = new Uint8Array(len), fd = openSync(path(key), 'r');
      try {
        for (let at = 0; at < len;) {
          const got = readSync(fd, out, at, len - at, off + at);
          if (got === 0) throw new Error(`@E the disk tier's entry ${key} is shorter than the ${size} bytes it wrote`);
          at += got;
        }
      } finally { closeSync(fd); }
      return out;
    },
    drop: (key, len) => {
      if (sizes.get(key) !== len) return;
      sizes.delete(key);
      live -= len;
      unlinkSync(path(key));
    },
  };
}
