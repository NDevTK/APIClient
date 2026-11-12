/* IndexedDB 3 over a directory, for a node host of the trusted zone's modules (engine/spill_zone.mjs): the part
   lib/spill-store.js uses. A database is a directory and an object store a directory in it; a record is a file
   named by a digest of its key, written with v8's serializer (HTML §2.7 StructuredSerialize, the clone IndexedDB
   stores); a Blob-valued field is a file of its own, read back with fs.openAsBlob, so a slice of it reads only its
   range, as Chromium's file-backed IndexedDB blobs do. Requests run in order inside their transaction, which
   settles with `complete` once every request has run, or `abort` when one throws (IndexedDB 3 §5.4 "Committing a
   transaction", §5.5 "Aborting a transaction"). Out-of-line keys only; no indexes, cursors or key ranges. */

import { createHash } from 'node:crypto';
import { existsSync, mkdirSync, openAsBlob, readdirSync, readFileSync, renameSync, rmSync, unlinkSync,
         writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { deserialize, serialize } from 'node:v8';

const BLOB_FIELD = 'indexeddb-files:blob';

function keyName(key) {
  const ok = (k) => typeof k === 'string' || (typeof k === 'number' && Number.isFinite(k)) ||
                    (Array.isArray(k) && k.every(ok));
  if (!ok(key)) throw new DOMException('the key is not a valid key', 'DataError');
  return createHash('sha256').update(JSON.stringify(key)).digest('hex');
}

function event(target) { return { target, type: 'success' }; }

class Request {
  constructor() { this.result = undefined; this.error = null; this.readyState = 'pending'; this.onsuccess = null;
                  this.onerror = null; }
}

class ObjectStore {
  constructor(tx, dir) { this._tx = tx; this._dir = dir; }
  _ask(write, run) {
    if (write && this._tx.mode !== 'readwrite')
      throw new DOMException('the transaction is read-only', 'ReadOnlyError');
    return this._tx._queue(run);
  }
  put(value, key) {
    const name = keyName(key);
    return this._ask(true, async () => {
      if (value === null || typeof value !== 'object')
        throw new DOMException('this store keeps object records only', 'DataError');
      const rec = {};
      for (const [f, v] of Object.entries(value)) {
        if (v instanceof Blob) {
          writeFileSync(join(this._dir, `${name}.${f}.blob`), new Uint8Array(await v.arrayBuffer()));
          rec[f] = { [BLOB_FIELD]: v.type };
        } else rec[f] = v;
      }
      writeFileSync(join(this._dir, `${name}.tmp`), serialize(rec));
      renameSync(join(this._dir, `${name}.tmp`), join(this._dir, `${name}.rec`));
      return key;
    });
  }
  get(key) {
    const name = keyName(key);
    return this._ask(false, async () => {
      const p = join(this._dir, `${name}.rec`);
      if (!existsSync(p)) return undefined;
      const rec = deserialize(readFileSync(p));
      for (const [f, v] of Object.entries(rec))
        if (v !== null && typeof v === 'object' && BLOB_FIELD in v)
          rec[f] = await openAsBlob(join(this._dir, `${name}.${f}.blob`), { type: v[BLOB_FIELD] });
      return rec;
    });
  }
  delete(key) {
    const name = keyName(key);
    return this._ask(true, async () => {
      for (const f of readdirSync(this._dir)) if (f.startsWith(name + '.')) unlinkSync(join(this._dir, f));
      return undefined;
    });
  }
  clear() {
    return this._ask(true, async () => {
      for (const f of readdirSync(this._dir)) unlinkSync(join(this._dir, f));
      return undefined;
    });
  }
}

class Transaction {
  constructor(db, names, mode) {
    this.db = db; this.mode = mode; this.error = null;
    this.oncomplete = null; this.onabort = null; this.onerror = null;
    this._names = names; this._runs = []; this._settled = false;
    queueMicrotask(() => this._drain());
  }
  objectStore(name) {
    if (!this._names.includes(name)) throw new DOMException(`${name} is not in this transaction's scope`, 'NotFoundError');
    return new ObjectStore(this, join(this.db._dir, name));
  }
  _queue(run) {
    if (this._settled) throw new DOMException('the transaction has finished', 'TransactionInactiveError');
    const r = new Request();
    this._runs.push([r, run]);
    return r;
  }
  async _drain() {
    for (let i = 0; i < this._runs.length; i++) {
      const [r, run] = this._runs[i];
      try { r.result = await run(); }
      catch (e) {
        r.error = e; r.readyState = 'done'; this.error = e; this._settled = true;
        if (r.onerror) r.onerror(event(r));
        if (this.onerror) this.onerror(event(this));
        if (this.onabort) this.onabort(event(this));
        return;
      }
      r.readyState = 'done';
      if (r.onsuccess) r.onsuccess(event(r));
    }
    this._settled = true;
    if (this.oncomplete) this.oncomplete(event(this));
  }
}

class Database {
  constructor(dir) { this._dir = dir; this.objectStoreNames = { contains: (n) => existsSync(join(dir, n)) }; }
  createObjectStore(name) { mkdirSync(join(this._dir, name)); return {}; }
  transaction(names, mode = 'readonly') {
    return new Transaction(this, Array.isArray(names) ? names : [names], mode);
  }
  close() {}
}

/* An IDBFactory whose databases live under `root`. */
export function filesIndexedDB(root) {
  return {
    open(name, version) {
      const r = new Request();
      queueMicrotask(() => {
        const dir = join(root, encodeURIComponent(name)), vf = join(dir, '.version');
        mkdirSync(dir, { recursive: true });
        const old = existsSync(vf) ? Number(readFileSync(vf, 'utf8')) : 0;
        if (version < old) {
          r.error = new DOMException(`version ${version} is below the stored ${old}`, 'VersionError');
          if (r.onerror) r.onerror(event(r));
          return;
        }
        r.result = new Database(dir);
        if (version > old) {
          if (r.onupgradeneeded) r.onupgradeneeded({ target: r, oldVersion: old, newVersion: version });
          writeFileSync(vf, String(version));
        }
        r.readyState = 'done';
        if (r.onsuccess) r.onsuccess(event(r));
      });
      return r;
    },
    deleteDatabase(name) { rmSync(join(root, encodeURIComponent(name)), { recursive: true, force: true }); },
  };
}
