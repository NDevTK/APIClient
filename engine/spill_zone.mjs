/* The fixture program's disk tier on the WASM host (engine/smoke_pre.js): the trusted zone's own
   extension/lib/spill-store.js, loaded into a vm context as the offscreen document loads it, over an
   IndexedDB-shaped store of files (engine/indexeddb_files.mjs) in a directory of its own under TMPDIR, removed
   when this process exits. `APICLIENT_SPILL_MAX_BYTES`, when set, is the share its live entries may take, the
   native host's (test_forced.c's TF_SPILL) on the same variable. The one instance is the fixture's document. */

import { mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { createContext, runInContext } from 'node:vm';
import { filesIndexedDB } from './indexeddb_files.mjs';
import { EXT_DIR } from './zone.mjs';

const SCRIPTS = ['check.js', 'lib/spill-store.js'];
/* The principal and routing id the zone states for the fixture's one instance. */
const PRINCIPAL = 'fixture', ROUTING_ID = 1;

function shareOf(env) {
  if (env === undefined) return null;
  const n = Number(env);
  if (!(Number.isSafeInteger(n) && n > 0)) throw new Error('APICLIENT_SPILL_MAX_BYTES takes a positive count of bytes');
  return n;
}

/* `Module.spillStore` for the fixture program (solver/spill_js.h's contract). */
export async function fixtureSpillStore() {
  const max = shareOf(process.env.APICLIENT_SPILL_MAX_BYTES);
  const dir = mkdtempSync(join(process.env.TMPDIR || tmpdir(), `apiclient-spill-${process.pid}-`));
  process.on('exit', () => rmSync(dir, { recursive: true, force: true }));
  const zone = createContext({ console, Blob, Uint8Array, DOMException, Promise, queueMicrotask });
  zone.self = zone;
  for (const f of SCRIPTS) runInContext(readFileSync(join(EXT_DIR, f), 'utf8'), zone, { filename: join(EXT_DIR, f) });
  await zone.spillStore.configure(filesIndexedDB(dir), (live) => max === null || live <= max);
  const inst = zone.spillStore.instance(PRINCIPAL, ROUTING_ID);
  return {
    write: async (parts) => {
      const all = new Uint8Array(parts.reduce((n, p) => n + p.length, 0));
      let at = 0;
      for (const p of parts) { all.set(p, at); at += p.length; }
      const k = await inst.write(all);
      return k === 0 ? null : k;
    },
    read: (key, off, len) => inst.readRange(key, off, len),
    drop: (key, len) => inst.drop(key, len),
  };
}
