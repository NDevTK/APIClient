/* IndexedDB 3 over a directory, for the node hosts of the trusted zone's scripts: every operation the zone performs.
   A database is a directory, an object store a directory in it, a record a file named by a digest of its key
   holding the key and the value's StructuredSerializeForStorage bytes (v8's serializer); a Blob in a value is a
   file of its own, read back with fs.openAsBlob so a slice reads only its range. A value or key a request answers
   is deserialized into the realm the factory serves (§6.2 "Object store retrieval operations"), carried there by
   a MessagePort moved into that realm.
   A transaction's changes are held in memory and written when it commits (§5.4 "Committing a transaction"); an
   abort drops them (§5.5 "Aborting a transaction"). A disk error while they are written ends the process, since
   the records written before it cannot be taken back. A database task is a setImmediate callback, and a
   transaction is deactivated by a later one, after the microtasks of the task that activated it (§2.7.1
   "Transaction lifecycle"). Absent rather than approximated: key paths, key generators, add, indexes, count,
   getKey, openKeyCursor, cursor advance and delete, versionchange and blocked, addEventListener, deleteDatabase. */

import { createHash } from 'node:crypto';
import { existsSync, mkdirSync, openAsBlob, readdirSync, readFileSync, renameSync, rmSync, unlinkSync,
         writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { types } from 'node:util';
import { deserialize, serialize } from 'node:v8';
import { isContext } from 'node:vm';
import { MessageChannel, moveMessagePortToContext, receiveMessageOnPort } from 'node:worker_threads';

const BLOB = 'indexeddb-files:blob';
const INVALID_VALUE = 'invalid value', INVALID_TYPE = 'invalid type';
const task = (fn) => setImmediate(fn);
const fail = (name, message) => new DOMException(message, name);

/* §7.4 "Convert a value to a key": a key is {type, value}, or one of the two invalid answers. */
function toKey(input, seen = new Set()) {
  if (seen.has(input)) return INVALID_VALUE;
  if (typeof input === 'number') return Number.isNaN(input) ? INVALID_VALUE : { type: 'number', value: input };
  if (types.isDate(input)) {
    const ms = Date.prototype.getTime.call(input);
    return Number.isNaN(ms) ? INVALID_VALUE : { type: 'date', value: ms };
  }
  if (typeof input === 'string') return { type: 'string', value: input };
  if (types.isArrayBuffer(input) || types.isSharedArrayBuffer(input) || types.isArrayBufferView(input)) {
    const view = types.isArrayBufferView(input);
    const buf = view ? input.buffer : input;
    if (types.isSharedArrayBuffer(buf)) return INVALID_TYPE;
    if (buf.detached) return INVALID_VALUE;
    return { type: 'binary', value: view ? new Uint8Array(buf, input.byteOffset, input.byteLength).slice()
                                         : new Uint8Array(buf).slice() };
  }
  if (Array.isArray(input)) {
    const len = input.length, keys = [];
    seen.add(input);
    for (let i = 0; i < len; i++) {
      if (!Object.prototype.hasOwnProperty.call(input, i)) return INVALID_VALUE;
      const k = toKey(input[i], seen);
      if (typeof k === 'string') return INVALID_VALUE;
      keys.push(k);
    }
    return { type: 'array', value: keys };
  }
  return INVALID_TYPE;
}

/* A key, or the DataError every method here throws for either invalid answer. */
function keyOf(input) {
  const k = toKey(input);
  if (typeof k === 'string') throw fail('DataError', `the value is not a valid key (${k})`);
  return k;
}

/* §2.4 "Keys": compare two keys. */
const TYPE_ORDER = { number: 0, date: 1, string: 2, binary: 3, array: 4 };
function cmp(a, b) {
  if (a.type !== b.type) return TYPE_ORDER[a.type] > TYPE_ORDER[b.type] ? 1 : -1;
  const va = a.value, vb = b.value;
  switch (a.type) {
    case 'number': case 'date': return va > vb ? 1 : va < vb ? -1 : 0;
    case 'string': return va < vb ? -1 : vb < va ? 1 : 0;
    case 'binary': case 'array': {
      const sub = a.type === 'array' ? cmp : (x, y) => (x > y ? 1 : x < y ? -1 : 0);
      for (let i = 0; i < Math.min(va.length, vb.length); i++) { const c = sub(va[i], vb[i]); if (c !== 0) return c; }
      return va.length > vb.length ? 1 : va.length < vb.length ? -1 : 0;
    }
  }
  throw new Error(`indexeddb_files: a key of type ${a.type} reached the comparison`);
}

/* §7.3 "Convert a key to a value", in this realm. */
function keyValue(k) {
  switch (k.type) {
    case 'number': case 'string': return k.value;
    case 'date': return new Date(k.value);
    case 'binary': return k.value.slice().buffer;
    case 'array': return k.value.map(keyValue);
  }
  throw new Error(`indexeddb_files: a key of type ${k.type} reached the conversion`);
}

/* A record's file name: one per key, equal keys (0 and -0 among them) naming one file. */
function keyName(key) {
  const form = (k) => k.type === 'array' ? ['a', ...k.value.map(form)]
    : k.type === 'binary' ? ['b', Buffer.from(k.value).toString('hex')] : [k.type[0], String(k.value)];
  return createHash('sha256').update(JSON.stringify(form(key))).digest('hex');
}

/* §2.9 "Key range" and §4.7 "The IDBKeyRange interface": `bound` and `includes`, the members the zone calls. */
const RANGE = Symbol('IDBKeyRange');
export class IDBKeyRange {
  constructor(token, lower, upper, lowerOpen, upperOpen) {
    if (token !== RANGE) throw new TypeError('Illegal constructor');
    this._lower = lower; this._upper = upper; this._lowerOpen = lowerOpen; this._upperOpen = upperOpen;
  }
  static bound(lower, upper, lowerOpen = false, upperOpen = false) {
    const lo = keyOf(lower), up = keyOf(upper);
    if (cmp(lo, up) > 0) throw fail('DataError', 'the lower bound is greater than the upper bound');
    return new IDBKeyRange(RANGE, lo, up, !!lowerOpen, !!upperOpen);
  }
  includes(key) { return inRange(this, keyOf(key)); }
}
const UNBOUNDED = new IDBKeyRange(RANGE, null, null, false, false);
function inRange(r, key) {
  const lo = r._lower === null ? 1 : cmp(key, r._lower), up = r._upper === null ? -1 : cmp(key, r._upper);
  return (lo > 0 || (lo === 0 && !r._lowerOpen)) && (up < 0 || (up === 0 && !r._upperOpen));
}
/* §2.9's "convert a value to a key range"; a range of one key carries it as `_only`. */
function toRange(value, nullDisallowed = false) {
  if (value instanceof IDBKeyRange) return value;
  if (value === undefined || value === null) {
    if (nullDisallowed) throw fail('DataError', 'this method takes a key or a key range, not null');
    return UNBOUNDED;
  }
  const k = keyOf(value), r = new IDBKeyRange(RANGE, k, k, false, false);
  r._only = k;
  return r;
}
const potentiallyValidRange = (v) => v instanceof IDBKeyRange || toKey(v) !== INVALID_TYPE;

/* Web IDL's [EnforceRange] conversion to an integer in [0, max]. */
function enforceRange(v, max, what) {
  const x = Number(v);
  if (!Number.isFinite(x)) throw new TypeError(`${what} is not a finite number`);
  const i = Math.trunc(x);
  if (i < 0 || i > max) throw new TypeError(`${what} is outside [0, ${max}]`);
  return i;
}

/* Replaces, in place, each value `f` maps to another through the arrays, objects, Maps and Sets of a structured
   clone's graph, in whichever realm it lives; a value reached twice is visited once. */
function rewrite(root, f) {
  const seen = new Set();
  const visit = (x) => {
    const y = f(x);
    if (y !== x || x === null || typeof x !== 'object' || seen.has(x)) return y;
    seen.add(x);
    if (types.isMap(x)) { const es = [...x]; x.clear(); for (const [k, v] of es) x.set(visit(k), visit(v)); }
    else if (types.isSet(x)) { const vs = [...x]; x.clear(); for (const v of vs) x.add(visit(v)); }
    else if (!types.isArrayBufferView(x) && !types.isAnyArrayBuffer(x) && !types.isDate(x) && !types.isRegExp(x) &&
             !types.isBoxedPrimitive(x))
      for (const k of Object.keys(x)) x[k] = visit(x[k]);
    return x;
  };
  return visit(root);
}
const isMarker = (x) => x !== null && typeof x === 'object' && Object.hasOwn(x, BLOB);

/* §5.11 "Clone a value" into the stored form: node's structured clone, which keeps a Blob a Blob, with each Blob
   then replaced by a marker naming its place in `blobs` and the rest serialized by v8. */
function storedValue(value) {
  const blobs = [];
  const graph = rewrite(structuredClone(value), (x) => (x instanceof Blob ? { [BLOB]: blobs.push(x) - 1 } : x));
  return { bytes: serialize(graph), blobs };
}

/* Carries a value of this realm into `realm` by the structured clone a MessagePort delivers. */
function carrier(realm) {
  if (realm === globalThis) return (v) => v;
  if (!isContext(realm)) throw new TypeError('filesIndexedDB serves this realm or a vm context, and was given neither');
  const { port1, port2 } = new MessageChannel();
  const into = moveMessagePortToContext(port2, realm);
  port1.unref();
  into.unref();
  return (v) => { port1.postMessage(v); return receiveMessageOnPort(into).message; };
}

/* A record file's contents, {name, key, bytes, blobTypes, dir}, or null for no record; a read the disk refuses is
   §6.2's NotReadableError. */
function readRecord(dir, name) {
  const p = join(dir, `${name}.rec`);
  if (!existsSync(p)) return null;
  let env;
  try { env = deserialize(readFileSync(p)); }
  catch (e) { throw fail('NotReadableError', `the record ${p} could not be read (${e.message})`); }
  return { name, key: env.key, bytes: env.bytes, blobTypes: env.blobTypes, dir };
}
function readStore(dir) {
  if (!existsSync(dir)) return [];
  return readdirSync(dir).filter((f) => f.endsWith('.rec')).map((f) => readRecord(dir, f.slice(0, -4)));
}

/* Calls each `on<type>` handler at `target` and, for a bubbling event, its parents (a request's transaction, a
   transaction's connection). A handler's exception is reported as uncaught, as a browser reports it; answers
   whether one threw and whether one canceled the event. */
function dispatch(target, type, { bubbles = false, cancelable = false, ...extra } = {}) {
  const ev = Object.assign({ type, target, currentTarget: null, bubbles, cancelable, defaultPrevented: false,
                             preventDefault() { if (this.cancelable) this.defaultPrevented = true; } }, extra);
  let threw = false;
  for (let t = target; t; t = bubbles ? t._parent() : null) {
    const h = t['on' + type];
    if (typeof h !== 'function') continue;
    ev.currentTarget = t;
    try { h.call(t, ev); } catch (e) { threw = true; queueMicrotask(() => { throw e; }); }
  }
  return { threw, canceled: ev.defaultPrevented };
}

/* A DOMStringList of a connection's or transaction's store names, sorted. */
function storeNames(names) {
  const a = [...names].sort();
  return { length: a.length, item: (i) => (i < a.length ? a[i] : null), contains: (n) => a.includes(String(n)),
           [Symbol.iterator]: () => a[Symbol.iterator]() };
}

/* §4.1 "The IDBRequest interface"; an open request also carries onupgradeneeded. */
class Request {
  constructor(source, transaction) {
    this.source = source; this.transaction = transaction; this.onsuccess = null; this.onerror = null;
    this._done = false; this._processed = false; this._result = undefined; this._error = null; this._op = null;
  }
  get result() {
    if (!this._done) throw fail('InvalidStateError', 'the request is still pending');
    return this._result;
  }
  get error() {
    if (!this._done) throw fail('InvalidStateError', 'the request is still pending');
    return this._error;
  }
  get readyState() { return this._done ? 'done' : 'pending'; }
  _parent() { return this.transaction; }
}

/* The record list one transaction sees of `store`: the store's records on disk under the changes it has made. */
class Stage {
  constructor() { this.fresh = false; this.puts = new Map(); }
}

/* §4.5 "The IDBObjectStore interface". */
class ObjectStore {
  constructor(tx, store) { this.transaction = tx; this._store = store; }
  get name() { return this._store.name; }
  get keyPath() { return null; }
  get autoIncrement() { return false; }
  _check(write) {
    if (this._store.deleted) throw fail('InvalidStateError', `the object store ${this._store.name} has been deleted`);
    if (this.transaction._state !== 'active') throw fail('TransactionInactiveError', 'the transaction is not active');
    if (write && this.transaction.mode === 'readonly') throw fail('ReadOnlyError', 'the transaction is read-only');
  }
  /* "add or put" with the no-overwrite flag false, over out-of-line keys: §6.1 "Object store storage operation". */
  put(value, key) {
    this._check(true);
    if (key === undefined) throw fail('DataError', 'this store has out-of-line keys and no key generator, so put needs a key');
    const k = keyOf(key), stored = this.transaction._clone(value), tx = this.transaction;
    return tx._ask(this, () => {
      tx._stage(this._store).puts.set(keyName(k), { name: keyName(k), key: k, ...stored });
      return tx._carry(keyValue(k));
    });
  }
  get(query) {
    this._check(false);
    const range = toRange(query, true), tx = this.transaction;
    return tx._ask(this, async () => {
      const r = range._only !== undefined ? tx._record(this._store, keyName(range._only))
        : tx._records(this._store).find((e) => inRange(range, e.key)) || null;
      return r === null ? undefined : (await tx._values([r]))[0];
    });
  }
  /* §6.4 "Object store deletion operation". */
  delete(query) {
    this._check(true);
    const range = toRange(query, true), tx = this.transaction;
    return tx._ask(this, () => {
      const st = tx._stage(this._store);
      if (range._only !== undefined) st.puts.set(keyName(range._only), null);
      else for (const e of tx._records(this._store)) if (inRange(range, e.key)) st.puts.set(e.name, null);
      return undefined;
    });
  }
  /* §6.6 "Object store clear operation". */
  clear() {
    this._check(true);
    const tx = this.transaction;
    return tx._ask(this, () => { const st = tx._stage(this._store); st.fresh = true; st.puts.clear(); return undefined; });
  }
  getAll(queryOrOptions, count) { return this._many('value', queryOrOptions, count); }
  getAllKeys(queryOrOptions, count) { return this._many('key', queryOrOptions, count); }
  /* §5.12 "Creating a request to retrieve multiple items" and §6.2's "retrieve multiple items". */
  _many(kind, queryOrOptions, count) {
    this._check(false);
    let range, direction = 'next';
    if (potentiallyValidRange(queryOrOptions)) range = toRange(queryOrOptions);
    else {
      if (queryOrOptions !== undefined && queryOrOptions !== null && typeof queryOrOptions !== 'object')
        throw new TypeError('the first argument is neither a key range nor an IDBGetAllOptions dictionary');
      const o = queryOrOptions || {};
      range = toRange(o.query);
      count = o.count;
      if (o.direction !== undefined) direction = o.direction;
    }
    if (!['next', 'nextunique', 'prev', 'prevunique'].includes(direction))
      throw new TypeError(`${direction} is not an IDBCursorDirection`);
    const n = count === undefined ? 0 : enforceRange(count, 2 ** 32 - 1, 'count'), tx = this.transaction;
    return tx._ask(this, async () => {
      let recs = tx._records(this._store).filter((e) => inRange(range, e.key));
      if (n > 0) recs = direction.startsWith('next') ? recs.slice(0, n) : recs.slice(-n);
      if (direction.startsWith('prev')) recs.reverse();
      return kind === 'key' ? tx._carry(recs.map((e) => keyValue(e.key))) : tx._values(recs);
    });
  }
  openCursor(query, direction = 'next') {
    this._check(false);
    const range = toRange(query);
    if (!['next', 'nextunique', 'prev', 'prevunique'].includes(direction))
      throw new TypeError(`${direction} is not an IDBCursorDirection`);
    const cursor = new Cursor(this, range, direction);
    cursor._request = this.transaction._ask(this, () => this._iterate(cursor));
    return cursor._request;
  }
  /* §6.7 "Cursor iteration operation" over this store, one step, to `key` when it is given. Keys are unique in an
     object store, so the unique directions visit what their plain ones do. */
  async _iterate(cursor, key) {
    const tx = this.transaction, next = cursor.direction.startsWith('next'), pos = cursor._position;
    const ok = (e) => (key === undefined || (next ? cmp(e.key, key) >= 0 : cmp(e.key, key) <= 0)) &&
                      (pos === undefined || (next ? cmp(e.key, pos) > 0 : cmp(e.key, pos) < 0)) &&
                      inRange(cursor._range, e.key);
    const recs = tx._records(this._store);
    const found = next ? recs.find(ok) : recs.findLast(ok);
    if (found === undefined) { cursor._key = undefined; cursor._keyValue = undefined; cursor.value = undefined; return null; }
    cursor._position = found.key;
    cursor._key = found.key;
    cursor._keyValue = tx._carry(keyValue(found.key));
    cursor.value = (await tx._values([found]))[0];
    cursor._gotValue = true;
    return cursor;
  }
}

/* §4.9 "The IDBCursor interface" over an object store (IDBCursorWithValue): continue and update. */
class Cursor {
  constructor(source, range, direction) {
    this.source = source; this.direction = direction; this.value = undefined;
    this._range = range; this._position = undefined; this._key = undefined; this._keyValue = undefined;
    this._gotValue = false; this._request = null;
  }
  get key() { return this._keyValue; }
  get primaryKey() { return this._keyValue; }
  get request() { return this._request; }
  continue(key) {
    const tx = this.source.transaction;
    if (tx._state !== 'active') throw fail('TransactionInactiveError', 'the transaction is not active');
    if (this.source._store.deleted) throw fail('InvalidStateError', 'the cursor\'s object store has been deleted');
    if (!this._gotValue) throw fail('InvalidStateError', 'the cursor is being iterated or has iterated past its end');
    let k;
    if (key !== undefined) {
      k = keyOf(key);
      const c = cmp(k, this._position);
      if (this.direction.startsWith('next') ? c <= 0 : c >= 0)
        throw fail('DataError', 'continue was given a key the cursor has already passed');
    }
    this._gotValue = false;
    this._request._processed = false;
    this._request._done = false;
    tx._ask(this.source, () => this.source._iterate(this, k), this._request);
  }
  update(value) {
    const tx = this.source.transaction;
    if (tx._state !== 'active') throw fail('TransactionInactiveError', 'the transaction is not active');
    if (tx.mode === 'readonly') throw fail('ReadOnlyError', 'the transaction is read-only');
    if (this.source._store.deleted) throw fail('InvalidStateError', 'the cursor\'s object store has been deleted');
    if (!this._gotValue) throw fail('InvalidStateError', 'the cursor is being iterated or has iterated past its end');
    const k = this._key, stored = tx._clone(value), store = this.source._store;
    return tx._ask(this, () => {
      tx._stage(store).puts.set(keyName(k), { name: keyName(k), key: k, ...stored });
      return tx._carry(keyValue(k));
    });
  }
}

/* §4.10 "The IDBTransaction interface", with §2.7.1's lifecycle. `open` is the open request of an upgrade
   transaction. Requests run one at a time in the order they were placed. */
class Transaction {
  constructor(conn, scope, mode, durability, open = null) {
    this.db = conn; this.mode = mode; this.durability = durability;
    this.oncomplete = null; this.onabort = null; this.onerror = null;
    this._scope = scope; this._open = open; this._error = null; this._state = 'active'; this._started = false;
    this._running = false; this._requests = []; this._staged = new Map(); this._dropped = []; this._created = new Set();
    this._handles = new Map(); this._carry = conn._carry;
    this._finished = new Promise((res) => { this._finish = res; });
    conn._db.live.push(this);
    if (open === null) {
      task(() => { if (this._state === 'active') this._state = 'inactive'; this._kick(); });
      conn._db.schedule();
    }
  }
  get error() { return this._error; }
  get objectStoreNames() { return storeNames(this._open ? this.db._stores.keys() : this._scope.map((s) => s.name)); }
  _parent() { return this.db; }
  objectStore(name) {
    if (this._state === 'finished') throw fail('InvalidStateError', 'the transaction has finished');
    name = String(name);
    const store = this._open ? this.db._stores.get(name) : this._scope.find((s) => s.name === name);
    if (store === undefined) throw fail('NotFoundError', `${name} is not in this transaction's scope`);
    if (!this._handles.has(store)) this._handles.set(store, new ObjectStore(this, store));
    return this._handles.get(store);
  }
  abort() {
    if (this._state === 'committing' || this._state === 'finished')
      throw fail('InvalidStateError', 'the transaction is committing or has finished');
    this._state = 'inactive';
    this._abort(null);
  }
  _stage(store) {
    if (!this._staged.has(store)) this._staged.set(store, new Stage());
    return this._staged.get(store);
  }
  /* The record named `name` this transaction sees, or null. */
  _record(store, name) {
    const st = this._staged.get(store);
    if (st && st.puts.has(name)) return st.puts.get(name);
    return st && st.fresh ? null : readRecord(store.dir, name);
  }
  /* Every record this transaction sees in `store`, in key order. */
  _records(store) {
    const st = this._staged.get(store), byName = new Map();
    if (!(st && st.fresh)) for (const e of readStore(store.dir)) byName.set(e.name, e);
    if (st) for (const [n, e] of st.puts) { if (e === null) byName.delete(n); else byName.set(n, e); }
    return [...byName.values()].sort((a, b) => cmp(a.key, b.key));
  }
  /* The records' values, deserialized into the factory's realm (§6.2), each Blob in place of its marker. */
  async _values(recs) {
    const blobs = await Promise.all(recs.map((e) => e.blobs || Promise.all(e.blobTypes.map((type, i) =>
      openAsBlob(join(e.dir, `${e.name}.${i}.blob`), { type }).catch((err) => {
        throw fail('NotReadableError', `a Blob of record ${e.name} could not be read (${err.message})`);
      })))));
    const out = this._carry(recs.map((e) => deserialize(e.bytes)));
    for (let i = 0; i < out.length; i++)
      if (blobs[i].length) out[i] = rewrite(out[i], (x) => (isMarker(x) ? blobs[i][x[BLOB]] : x));
    return out;
  }
  /* §5.11 "Clone a value": inactive while the value is serialized, so a getter it runs places no request. */
  _clone(value) {
    if (this._state !== 'active') throw new Error('indexeddb_files: a value was cloned outside an active transaction');
    this._state = 'inactive';
    try { return storedValue(value); } finally { this._state = 'active'; }
  }
  /* §5.6 "Asynchronously executing a request": `op` answers the result or throws the DOMException it fails with. */
  _ask(source, op, request = new Request(source, this)) {
    if (this._state !== 'active') throw new Error('indexeddb_files: a request was placed against an inactive transaction');
    request._op = op;
    this._requests.push(request);
    this._kick();
    return request;
  }
  _kick() { if (this._started && !this._running && this._state !== 'finished') this._run(); }
  async _run() {
    this._running = true;
    try {
      for (let r; (r = this._requests.find((q) => !q._processed)) !== undefined;) {
        let result, failed = false;
        try { result = await r._op(); }
        catch (e) { if (!(e instanceof DOMException)) throw e; result = e; failed = true; }
        if (this._state === 'finished') return;
        r._processed = true;
        await this._deliver(r, result, failed);
      }
    } finally { this._running = false; }
    if (this._started && this._state === 'inactive' && this._requests.length === 0) this._commit();
  }
  /* §5.6's queued steps, then §5.9 "Firing a success event" or §5.10 "Firing an error event". The steps after the
     dispatch run a task later, behind the microtasks its handlers queued, which a browser runs inside it. */
  _deliver(r, result, failed) {
    return new Promise((done) => task(() => {
      if (this._state === 'finished') return done();
      this._requests.splice(this._requests.indexOf(r), 1);
      r._done = true;
      r._result = failed ? undefined : result;
      r._error = failed ? result : null;
      if (this._state === 'inactive') this._state = 'active';
      const out = dispatch(r, failed ? 'error' : 'success', failed ? { bubbles: true, cancelable: true } : {});
      task(() => {
        if (this._state === 'active') this._state = 'inactive';
        if (out.threw) this._abort(fail('AbortError', 'an event handler of one of the transaction\'s requests threw'));
        else if (failed && !out.canceled) this._abort(r._error);
        done();
      });
    }));
  }
  /* §5.4 "Committing a transaction". */
  _commit() {
    this._state = 'committing';
    this._write().then(() => task(() => {
      this._state = 'finished';
      this._retire();
      dispatch(this, 'complete');
      if (this._open) this._open.transaction = null;
      this._finish();
    }), (e) => queueMicrotask(() => {
      throw new Error('indexeddb_files: a commit failed partway through writing its changes, so the store holds ' +
                      'part of a transaction', { cause: e });
    }));
  }
  async _write() {
    const db = this.db._db;
    for (const s of this._dropped) rmSync(s.dir, { recursive: true, force: true });
    if (this._open) mkdirSync(join(db.dir, 'stores'), { recursive: true });
    for (const [s, st] of this._staged) {
      if (st.fresh) { rmSync(s.dir, { recursive: true, force: true }); mkdirSync(s.dir); }
      const files = new Map();
      for (const f of readdirSync(s.dir)) { const n = f.slice(0, f.indexOf('.')); files.set(n, [...(files.get(n) || []), f]); }
      for (const [name, rec] of st.puts) {
        for (const f of files.get(name) || []) unlinkSync(join(s.dir, f));
        if (rec === null) continue;
        for (const [i, b] of rec.blobs.entries())
          writeFileSync(join(s.dir, `${name}.${i}.blob`), new Uint8Array(await b.arrayBuffer()));
        writeFileSync(join(s.dir, `${name}.tmp`), serialize({ key: rec.key, bytes: rec.bytes, blobTypes: rec.blobs.map((b) => b.type) }));
        renameSync(join(s.dir, `${name}.tmp`), join(s.dir, `${name}.rec`));
      }
    }
    if (this._open) {
      writeFileSync(join(db.dir, '.version'), String(this.db._version));
      db.version = this.db._version;
      db.stores = new Map(this.db._stores);
    }
  }
  /* §5.5 "Aborting a transaction", and for an upgrade §5.8 "Aborting an upgrade transaction". */
  _abort(error) {
    if (this._state === 'finished') return;
    const conn = this.db, db = conn._db;
    if (this._open) {
      for (const s of this._dropped) s.deleted = false;
      for (const s of this._created) s.deleted = true;
      conn._version = db.version;
      conn._stores = new Map(db.stores);
    }
    this._staged.clear();
    this._dropped = [];
    this._state = 'finished';
    this._error = error;
    const pending = this._requests;
    this._requests = [];
    for (const r of pending) {
      r._processed = true;
      task(() => {
        r._done = true; r._result = undefined; r._error = fail('AbortError', 'the transaction was aborted');
        dispatch(r, 'error', { bubbles: true, cancelable: true });
      });
    }
    task(() => {
      this._retire();
      dispatch(this, 'abort', { bubbles: true });
      if (this._open) {
        this._open.transaction = null; this._open._result = undefined; this._open._done = false;
        conn.close();
      }
      this._finish();
    });
  }
  _retire() {
    const db = this.db._db;
    db.live.splice(db.live.indexOf(this), 1);
    if (db.upgrade === this) db.upgrade = null;
    this.db._closeIfDone();
    db.schedule();
  }
}

/* §4.4 "The IDBDatabase interface": one connection, with its own version and object store set. */
class Connection {
  constructor(db, name, version, carry) {
    this.name = name; this.onabort = null; this.onerror = null; this.onclose = null; this.onversionchange = null;
    this._db = db; this._version = version; this._stores = new Map(db.stores); this._carry = carry;
    this._closePending = false; this._closed = false;
    db.connections.add(this);
  }
  get version() { return this._version; }
  get objectStoreNames() { return storeNames(this._stores.keys()); }
  _parent() { return null; }
  _upgrade() {
    const tx = this._db.upgrade;
    if (tx === null) throw fail('InvalidStateError', 'this method runs only inside an upgrade transaction');
    if (tx._state !== 'active') throw fail('TransactionInactiveError', 'the upgrade transaction is not active');
    return tx;
  }
  createObjectStore(name, options = {}) {
    const tx = this._upgrade();
    name = String(name);
    if ((options.keyPath !== undefined && options.keyPath !== null) || options.autoIncrement)
      throw new Error('indexeddb_files: key paths and key generators are not built; build §7.1 "Extract a key from ' +
                      'a value" and §2.11 "Key generators" for the store that asks for one');
    if (this._stores.has(name)) throw fail('ConstraintError', `an object store named ${name} already exists`);
    const store = { name, dir: join(this._db.dir, 'stores', encodeURIComponent(name)), deleted: false };
    this._stores.set(name, store);
    tx._created.add(store);
    tx._stage(store).fresh = true;
    return tx.objectStore(name);
  }
  deleteObjectStore(name) {
    const tx = this._upgrade();
    const store = this._stores.get(String(name));
    if (store === undefined) throw fail('NotFoundError', `there is no object store named ${name}`);
    this._stores.delete(store.name);
    store.deleted = true;
    tx._staged.delete(store);
    if (!tx._created.delete(store)) tx._dropped.push(store);
  }
  transaction(storeNames, mode = 'readonly', options = {}) {
    if (this._db.upgrade !== null && this._db.upgrade.db === this)
      throw fail('InvalidStateError', 'an upgrade transaction is live on this connection');
    if (this._closePending) throw fail('InvalidStateError', 'the connection is closing');
    const names = [...new Set(typeof storeNames === 'string' ? [storeNames] : Array.from(storeNames, String))];
    const scope = names.map((n) => {
      if (!this._stores.has(n)) throw fail('NotFoundError', `there is no object store named ${n}`);
      return this._stores.get(n);
    });
    if (scope.length === 0) throw fail('InvalidAccessError', 'a transaction needs at least one object store');
    if (mode !== 'readonly' && mode !== 'readwrite') throw new TypeError(`${mode} is not an IDBTransactionMode`);
    const durability = options.durability === undefined ? 'default' : options.durability;
    if (!['default', 'strict', 'relaxed'].includes(durability))
      throw new TypeError(`${durability} is not an IDBTransactionDurability`);
    return new Transaction(this, scope, mode, durability);
  }
  /* §5.2 "Closing a database connection": closed once its transactions have finished. */
  close() { this._closePending = true; this._closeIfDone(); }
  _closeIfDone() {
    if (!this._closePending || this._db.live.some((t) => t.db === this)) return;
    this._closed = true;
    this._db.connections.delete(this);
  }
}

/* A database's state shared by its connections: what is committed, its connection queue (§2.8.2 "Connection
   queues") and its live transactions in creation order. */
class DatabaseState {
  constructor(dir) {
    this.dir = dir; this.version = 0; this.stores = new Map(); this.connections = new Set(); this.live = [];
    this.upgrade = null; this.queue = Promise.resolve();
    if (existsSync(join(dir, '.version'))) {
      this.version = Number(readFileSync(join(dir, '.version'), 'utf8'));
      for (const e of readdirSync(join(dir, 'stores'))) {
        const name = decodeURIComponent(e);
        this.stores.set(name, { name, dir: join(dir, 'stores', e), deleted: false });
      }
    }
  }
  /* §2.7.2 "Transaction scheduling": a transaction starts once no earlier live one with an overlapping scope is
     read/write, or, for a read/write one, once no earlier live one overlaps at all. A live upgrade transaction
     (scope null) overlaps every other. */
  schedule() {
    this.live.forEach((t, i) => {
      if (t._started) return;
      const blocked = this.live.slice(0, i).some((u) => (t.mode !== 'readonly' || u.mode !== 'readonly') &&
                                                        (u._scope === null || u._scope.some((s) => t._scope.includes(s))));
      if (!blocked) { t._started = true; t._kick(); }
    });
  }
}

/* §5.7 "Upgrading a database": answers once the upgrade transaction has finished. */
function upgrade(conn, version, request) {
  const db = conn._db, old = db.version;
  const tx = new Transaction(conn, null, 'versionchange', 'default', request);
  db.upgrade = tx;
  tx._state = 'inactive';
  tx._started = true;
  task(() => {
    request._result = conn; request.transaction = tx; request._done = true;
    tx._state = 'active';
    const { threw } = dispatch(request, 'upgradeneeded', { oldVersion: old, newVersion: version });
    task(() => {
      if (tx._state === 'active') tx._state = 'inactive';
      if (threw) tx._abort(fail('AbortError', 'the upgradeneeded handler threw'));
      else tx._kick();
    });
  });
  return tx._finished;
}

/* §5.1 "Opening a database connection", then §4.3's queued steps that settle the open request. */
async function openConnection(db, name, version, request, carry) {
  if (version === undefined) version = db.version === 0 ? 1 : db.version;
  let result;
  if (db.version > version) result = fail('VersionError', `version ${version} is below the stored ${db.version}`);
  else {
    const conn = new Connection(db, name, version, carry);
    if (db.version < version) {
      if (db.connections.size > 1)
        throw new Error(`indexeddb_files: an upgrade of ${name} found another open connection; build the ` +
                        'versionchange and blocked events of §5.1 so it can wait for them to close');
      await upgrade(conn, version, request);
    }
    result = conn._closed ? fail('AbortError', 'the upgrade transaction was aborted') : conn;
  }
  await new Promise((res) => task(() => {
    request._done = true;
    if (result instanceof DOMException) {
      request._result = undefined; request._error = result;
      dispatch(request, 'error', { bubbles: true, cancelable: true });
    } else {
      request._result = result; request._error = null;
      dispatch(request, 'success');
    }
    res();
  }));
}

/* An IDBFactory whose databases live under `root`, its objects standing for the interfaces of `realm` (this
   realm, or a vm context), into which every value and key a request answers is deserialized. */
export function filesIndexedDB(root, realm = globalThis) {
  const carry = carrier(realm), dbs = new Map();
  return {
    /* §4.3 "The IDBFactory interface": open(name, version). */
    open(name, version) {
      name = String(name);
      if (version !== undefined) {
        version = enforceRange(version, Number.MAX_SAFE_INTEGER, 'version');
        if (version === 0) throw new TypeError('an IndexedDB version is at least 1');
      }
      const request = new Request(null, null);
      request.onupgradeneeded = null;
      request.onblocked = null;
      if (!dbs.has(name)) dbs.set(name, new DatabaseState(join(root, encodeURIComponent(name))));
      const db = dbs.get(name);
      db.queue = db.queue.then(() => openConnection(db, name, version, request, carry));
      return request;
    },
  };
}
