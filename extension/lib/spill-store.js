// lib/spill-store.js — the engine's disk tier in the trusted zone (engine/host/solver/spill_js.h).
//
// At its RAM floor an engine instance moves the bytes of a written stub and the entries of a frozen heap segment
// out of its memory and reads them back within its own life. The bytes hold C pointers into that instance's
// memory, so an entry is worth nothing to any other instance and nothing once its instance has ended. The zone
// keeps them in IndexedDB, keyed by the instance's principal and its routing id, both the zone's own record of
// the instance and never a word the engine states: the engine names only the entry, a counter this zone mints
// per instance, so one instance cannot name another's entries. The database is emptied when this zone opens it,
// since an entry outliving the zone that wrote it has no instance left to read it.
//
// A write past the configured disk share is refused, which is the disk's floor: the instance keeps the bytes and
// reaches its RAM floor. The share is the host's: `configure` takes `admit(liveBytes)`.

(function (g) {
  "use strict";

  const DB_NAME = "apiclient-spill", DB_VERSION = 1, STORE = "entries";

  let _factory = null, _admit = null, _db = null;
  /* Live bytes over every instance, and each instance's entries: routing key -> Map(entry -> size). */
  let _live = 0;
  const _instances = new Map();
  const _stats = { written: 0, read: 0, dropped: 0, refusedShare: 0, refusedDisk: 0, refusedName: 0 };

  function instanceKey(principal, routingId) { return JSON.stringify([principal, routingId]); }

  /* One transaction over the entries, settled by `complete` (IndexedDB 3 §5.4: the changes are written before
     it fires) or `abort`. `relaxed` durability: an entry need not survive a crash of this zone, whose instances
     die with it. */
  function tx(mode, ask) {
    return new Promise((res, rej) => {
      const t = _db.transaction(STORE, mode, { durability: "relaxed" });
      const r = ask(t.objectStore(STORE));
      t.oncomplete = () => res(r.result);
      t.onabort = () => rej(t.error);
    });
  }

  function open() {
    return new Promise((res, rej) => {
      const r = _factory.open(DB_NAME, DB_VERSION);
      r.onupgradeneeded = () => { r.result.createObjectStore(STORE); };
      r.onsuccess = () => res(r.result);
      r.onerror = () => rej(r.error);
    });
  }

  /* `factory` is an IDBFactory (the offscreen document's `indexedDB`, or engine/indexeddb_files.mjs's in a node
     host); `admit(liveBytes)` answers, or promises, whether the disk tier may hold that many bytes. */
  async function configure(factory, admit) {
    DCHECK(_factory === null, "the disk tier was configured twice — its live count would describe two stores");
    DCHECK(!!factory && typeof factory.open === "function" && typeof admit === "function",
           "the disk tier was configured without an IDBFactory or without the share it admits writes against");
    _factory = factory;
    _admit = admit;
    _db = await open();
    await tx("readwrite", (s) => s.clear());
  }

  /* The store one instance's renderer asks, bound to the zone's record of it. */
  function instance(principal, routingId) {
    DCHECK(_db !== null, "an instance's disk tier was asked before the zone configured it");
    DCHECK(typeof principal === "string" && principal !== "" && Number.isSafeInteger(routingId) && routingId > 0,
           "an instance's disk tier was bound without the zone's principal and routing id for it");
    const ik = instanceKey(principal, routingId);
    DCHECK(!_instances.has(ik), "two disk tiers were bound for one instance (" + ik + ")");
    const sizes = new Map();
    let next = 1;
    _instances.set(ik, sizes);
    return {
      /* The entry's bytes, stored; answers its name, a positive integer, or 0 when the share refuses them. */
      async write(bytes) {
        DCHECK(bytes instanceof Uint8Array, "a disk tier write carried no bytes");
        if (!(await _admit(_live + bytes.length))) { _stats.refusedShare++; return 0; }
        const k = next++;
        _live += bytes.length;
        sizes.set(k, bytes.length);
        try {
          await tx("readwrite", (s) => s.put({ principal, routingId, size: bytes.length, bytes: new Blob([bytes]) },
                                            [principal, routingId, k]));
        } catch (e) {
          /* The disk refused the transaction (a full disk, an evicted origin): the same floor as the share's. */
          RETHROW_FATAL(e);
          _live -= bytes.length;
          sizes.delete(k);
          _stats.refusedDisk++;
          return 0;
        }
        _stats.written++;
        return k;
      },
      /* `length` bytes of entry `key` from `offset` on, or null for an entry or range this instance does not
         hold: the renderer's request is input, refused rather than asserted on. */
      async readRange(key, offset, length) {
        const size = sizes.get(key);
        if (size === undefined || !(Number.isSafeInteger(offset) && Number.isSafeInteger(length) && offset >= 0 &&
                                    length >= 0 && offset + length <= size)) {
          _stats.refusedName++;
          return null;
        }
        const rec = await tx("readonly", (s) => s.get([principal, routingId, key]));
        CHECK(!!rec && rec.principal === principal && rec.routingId === routingId && rec.size === size,
              "the disk tier's record of entry " + key + " is not the one this zone wrote for " + ik);
        _stats.read++;
        return new Uint8Array(await rec.bytes.slice(offset, offset + length).arrayBuffer());
      },
      drop(key, length) {
        const size = sizes.get(key);
        if (size === undefined || size !== length) { _stats.refusedName++; return; }
        sizes.delete(key);
        _live -= size;
        _stats.dropped++;
        tx("readwrite", (s) => s.delete([principal, routingId, key])).catch((e) => RETHROW_FATAL(e));
      },
    };
  }

  /* An instance ended: its entries can no longer be read, so they go. */
  async function release(principal, routingId) {
    const ik = instanceKey(principal, routingId), sizes = _instances.get(ik);
    if (sizes === undefined) return;
    _instances.delete(ik);
    for (const size of sizes.values()) _live -= size;
    const keys = [...sizes.keys()];
    if (keys.length)
      await tx("readwrite", (s) => { let r; for (const k of keys) r = s.delete([principal, routingId, k]); return r; });
  }

  function stats() { return Object.assign({ live: _live, instances: _instances.size }, _stats); }

  g.spillStore = { configure, instance, release, stats };
})(self);
