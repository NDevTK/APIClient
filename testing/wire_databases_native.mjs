// What a page has kept in its databases, as it reads it, as a shared worker of its site does that has them open too, and once the browser was closed and
// started again on the same profile: Indexed Database API §2.7.2 Transaction scheduling and §2.8.2 Connection queues between two renderers, and what
// `Clear-Site-Data` leaves of them. What this browser does is compared with what Chrome does with the same pages.
//
//   node testing/wire_databases_native.mjs --host <apiclient-host> --chrome <Chrome's binary>
"use strict";
import { spawn } from 'node:child_process';
import { existsSync, mkdtempSync, readFileSync, readdirSync } from 'node:fs';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { removeProfile } from './chrome_launch.mjs';
import { hostArguments, killsLate, report } from './host_session.mjs';

const args = hostArguments('wire_databases_native.mjs', ['host', 'chrome']);

/* What the page and the worker have to do with a database. */
const HELPS = `const wait = (ms) => new Promise((r) => setTimeout(r, ms));
const shown = (v) => v === undefined ? 'nothing' : typeof v === 'number' || typeof v === 'boolean' || v === null ? String(v) : typeof v === 'string' ? JSON.stringify(v)
  : typeof v === 'bigint' ? v + 'n' : v instanceof Date ? 'Date ' + v.getTime() : v instanceof RegExp ? String(v) : v instanceof Map ? 'Map{' + [...v].map(shown) + '}' : v instanceof Set ? 'Set{' + [...v].map(shown) + '}'
  : v instanceof ArrayBuffer ? 'bytes ' + new Uint8Array(v) : ArrayBuffer.isView(v) ? v.constructor.name + ' ' + v : v instanceof Blob ? 'Blob ' + v.type + ' ' + v.size : v instanceof Error ? v.name + ' ' + v.message
  : Array.isArray(v) ? '[' + v.map(shown) + ']' : '{' + Object.keys(v).map((k) => k + ':' + shown(v[k])) + '}';
const asked = (r) => new Promise((good, bad) => { r.onsuccess = () => good(r.result); r.onerror = (e) => { e.preventDefault(); bad(r.error); }; });
const over = (t) => new Promise((r) => { t.oncomplete = () => r('complete'); t.onabort = () => r('abort ' + (t.error ? t.error.name : t.error)); });
const opens = (name, version, upgrades = () => 0, hears = () => 0) => new Promise((good, bad) => { const r = version ? indexedDB.open(name, version) : indexedDB.open(name);
  r.onupgradeneeded = (e) => { hears('upgrade ' + e.oldVersion + ' ' + e.newVersion); upgrades(r.result, r.transaction, e); }; r.onblocked = (e) => hears('blocked ' + e.oldVersion + ' ' + e.newVersion);
  r.onsuccess = () => good(r.result); r.onerror = (e) => { e.preventDefault(); bad(r.error); }; });
const deletes = (name, hears = () => 0) => new Promise((good) => { const r = indexedDB.deleteDatabase(name); r.onblocked = (e) => hears('blocked ' + e.oldVersion + ' ' + e.newVersion); r.onsuccess = (e) => good(e.oldVersion + ' ' + e.newVersion); });
const weighs = async () => { const e = await navigator.storage.estimate(), all = Object.values(e.usageDetails); return [Object.keys(e), Object.keys(e.usageDetails), e.quota - e.usage, all.reduce((a, b) => a + b, 0) === e.usage,
  await new Promise((r) => navigator.webkitTemporaryStorage.queryUsageAndQuota((usage, quota) => r(quota - usage)))].join(' '); };
const lists = async () => (await indexedDB.databases()).map((of) => of.name + ' ' + of.version).sort().join();
const all = async (db) => { const said = [db.name + ' ' + db.version + ' ' + [...db.objectStoreNames]]; if (!db.objectStoreNames.length) return said; const t = db.transaction([...db.objectStoreNames]);
  for (const name of db.objectStoreNames) { const s = t.objectStore(name); said.push(name + ' by ' + shown(s.keyPath) + ' ' + s.autoIncrement + ': ' + (await asked(s.getAllKeys())).map(shown));
    for (const v of await asked(s.getAll())) said.push('  ' + shown(v));
    for (const of of s.indexNames) { const i = s.index(of); said.push('  ' + of + ' by ' + shown(i.keyPath) + ' ' + i.unique + i.multiEntry + ': ' + (await asked(i.getAllKeys())).map(shown)); } } return said; };`;
/* The worker does what the page writes to it, in the name of `db`, and answers with what it heard meanwhile. */
const WORKER = `${HELPS} let db, heard = []; const hears = (what) => heard.push(what), Go = (async () => 0).constructor;
onconnect = ({ ports: [port] }) => { port.onmessage = async ({ data }) => { let said; try { said = await new Go('hears', data)(hears); } catch (e) { said = e.name + ' ' + e.message; } port.postMessage([said, heard]); heard = []; }; };`;
const PAGE = `const told = [], say = (...of) => told.push(of.join(' ')), hears = (what) => say('heard', what);
const worker = new SharedWorker('/worker.js'); const has = (does) => new Promise((r) => { worker.port.onmessage = ({ data }) => r(data); worker.port.postMessage(does); });
const shows = async (when, db) => (await all(db)).forEach((line) => say(when, line));`;

/* What the keys that were kept do: one that is not extractable is still the same one. */
const KEYS = `const { pair, secret } = await asked(stays.transaction('s').objectStore('s').get('keys')), word = new Uint8Array([1, 2]), how = { name: 'ECDSA', hash: 'SHA-256' };
say('the keys', [pair.privateKey, pair.publicKey, secret].map((k) => [k.type, k.extractable, JSON.stringify(k.algorithm), k.usages].join(' ')).join('; '), await crypto.subtle.verify(how, pair.publicKey, await crypto.subtle.sign(how, pair.privateKey, word), word),
  new Uint8Array(await crypto.subtle.encrypt({ name: 'AES-GCM', iv: new Uint8Array(12) }, secret, word)));`;
const FIRST = `say('at first', await lists()); say('weighs', await weighs());
let db = await opens('kept', 2, (db) => {
  const people = db.createObjectStore('people', { keyPath: 'id' }); people.createIndex('name', 'name', { unique: true }); people.createIndex('tags', 'tags', { multiEntry: true }); people.createIndex('both', ['name', 'at.x']);
  db.createObjectStore('log', { autoIncrement: true }).add('first'); db.createObjectStore('any');
}, hears);
let t = db.transaction(['people', 'any', 'log'], 'readwrite'), any = t.objectStore('any');
t.objectStore('people').put({ id: 1, name: 'a', tags: ['x', 'y', 'x'], at: { x: 1 } }); t.objectStore('people').put({ id: 2, name: 'b', tags: 'x' }); t.objectStore('people').put({ id: 'three', at: [1, , 3] });
[[-1.5, -0], [new Date(5), new Date(7)], ['', 'text \\ud800'], [new Uint8Array([3, 1]), new Uint16Array([1, 2])], [[1, 'a', [new Date(1)]], new Map([[1, new Set(['s'])]])], ['big', 2n ** 70n], ['re', /a+/gi], ['bytes', new Uint8Array([1, 2, 3]).buffer], ['blob', new Blob(['four'], { type: 'text/x' })], ['nothing', undefined], ['nested', { a: { b: [null, NaN, Infinity, true] } }]].forEach(([k, v]) => any.put(v, k));
any.add('again', '').onerror = (e) => { say('add', e.target.error.name); e.preventDefault(); }; t.objectStore('log').add('second');
say('written', await over(t)); await shows('written', db); say('lists', await lists());
say('the blob', await (await asked(db.transaction('any').objectStore('any').get('blob'))).text());
say('the worker', JSON.stringify(await has("db = await opens('kept', undefined, undefined, hears); db.onversionchange = (e) => { hears('change ' + e.oldVersion + ' ' + e.newVersion); }; return (await all(db)).concat(await lists());").catch((e) => e.name)));
// Two that write the same store go one behind the other, and the second finds what the first wrote.
t = db.transaction('log', 'readwrite'); let goes = true; const log = t.objectStore('log'), goesOn = () => { if (goes) log.get(1).onsuccess = goesOn; else log.add('of the page'); }; goesOn();
const second = has("const t = db.transaction('log', 'readwrite'), s = t.objectStore('log'); const found = await asked(s.getAll()); s.add('of the worker'); return [found, await over(t)];");
await wait(200); goes = false; const end = await over(t);
say('one behind the other', end, JSON.stringify(await second)); say('and then', shown(await asked(db.transaction('log').objectStore('log').getAll())));
// One that only reads beside it, and one of another store.
t = db.transaction('log'); const read = over(t); say('reads beside', JSON.stringify(await has("const t = db.transaction('log'); return await asked(t.objectStore('log').count());")), await read);
// An upgrade waits for the worker's connection.
db.close(); const closed = new Promise((r) => setTimeout(() => has("db.close(); return 'closed';").then(r), 300));
db = await opens('kept', 3, (db, t) => { say('names', [...db.objectStoreNames], [...t.objectStore('people').indexNames]); db.deleteObjectStore('any'); const s = t.objectStore('people'); s.deleteIndex('both'); s.createIndex('id', 'id'); s.index('name').name = 'called'; t.objectStore('log').name = 'lines'; db.createObjectStore('later'); }, hears);
say('the worker', JSON.stringify(await closed)); await shows('upgraded', db); say('the worker', JSON.stringify(await has("db = await opens('kept', undefined, undefined, hears); db.onversionchange = () => { hears('closes'); db.close(); }; const said = await all(db); return said;")));
say('of an old one', await opens('kept', 2).catch((e) => e.name + ' ' + e.message));
// An upgrade that is taken back.
db.close(); say('taken back', await opens('kept', 4, (db, t) => { db.createObjectStore('never'); t.objectStore('lines').clear(); t.abort(); }, hears).catch((e) => e.name + ' ' + e.message));
db = await opens('kept'); await shows('as before', db); say('the worker', JSON.stringify(await has("return 'heard';")));
t = db.transaction('lines', 'readwrite'); t.objectStore('lines').clear(); t.objectStore('lines').add('gone'); t.abort(); say(await over(t));
t = db.transaction('lines', 'readwrite'); t.objectStore('lines').delete(IDBKeyRange.upperBound(2)); t.objectStore('lines').put('put', 20); say(await over(t));
// Another one is deleted while the worker has it open.
await has("db = await opens('other', 7, (db) => db.createObjectStore('s'), hears); db.onversionchange = (e) => { hears('change ' + e.oldVersion + ' ' + e.newVersion); db.close(); }; return 0;"); say('both', await lists());
say('deleted', await deletes('other', hears), await lists(), JSON.stringify(await has("return await lists();"))); say('none', await deletes('never was'));
const stays = await opens('stays', 1, (db) => db.createObjectStore('s')), made = { pair: await crypto.subtle.generateKey({ name: 'ECDSA', namedCurve: 'P-256' }, false, ['sign', 'verify']), secret: await crypto.subtle.importKey('raw', new Uint8Array(16).fill(7), 'AES-GCM', false, ['encrypt']) };
t = stays.transaction('s', 'readwrite'); t.objectStore('s').put(made, 'keys'); await over(t); ${KEYS}`;
const SECOND = `say('at first', await lists()); say('weighs', await weighs()); let db = await opens('kept', undefined, undefined, hears); await shows('the next day', db);
let t = db.transaction('lines', 'readwrite'); say('the next number', await asked(t.objectStore('lines').add('the next day'))); await over(t);
say('found', shown(await asked(db.transaction('people').objectStore('people').index('called').get('b'))));
const stays = await opens('stays'); ${KEYS}
const ends = new Promise((r) => { db.onclose = (e) => r(e.type); }); say('open at the end', await lists()); await fetch('/clears'); say('cleared', await ends, await lists(), await weighs());
try { db.transaction('lines'); } catch (e) { say('behind it', e.name); } db = await opens('kept', undefined, undefined, hears); say('anew', db.version, [...db.objectStoreNames].length);
t = await opens('new', 1, (db) => db.createObjectStore('s').put('v', 'k'));`;
const THIRD = `say('at first', await lists()); await shows('new', await opens('new'));`;
const SESSIONS = [FIRST, SECOND, THIRD];

/* What the page of each session said, as `run` has a browser at its address until it is through. */
async function told(run, looks = () => null) {
  const all = [], ends = [];
  let session = 0, isOver = false;
  const page = (does) => `<!doctype html><title>databases</title><body><script>${HELPS} ${PAGE}
    (async () => { try { ${does} } catch (e) { say('threw', e.name, e.message); } await fetch('/told', { method: 'POST', body: JSON.stringify(told) }); })();</script>`;
  const server = createServer((req, res) => {
    const text = (kind, body, more = {}) => res.writeHead(200, { 'content-type': kind, 'cache-control': 'no-store', ...more }).end(body);
    if (req.url === '/') return text('text/html', page(SESSIONS[session]));
    if (req.url === '/worker.js') return text('text/javascript', WORKER);
    if (req.url === '/clears') return text('text/plain', '', { 'clear-site-data': '"storage"' });
    if (req.url !== '/told') return res.writeHead(404).end();
    let body = '';
    req.on('data', (of) => { body += of; }).on('end', () => { JSON.parse(body).forEach((line, i) => all.push([`${session} ${i}`, line])); res.end(); isOver = true; });
    return undefined;
  });
  await new Promise((r) => server.listen(0, '127.0.0.1', r));
  const profile = mkdtempSync(join(tmpdir(), 'databases-'));
  for (; session < SESSIONS.length; session++) {
    isOver = false;
    const browser = run(profile, `http://a.localhost:${server.address().port}/`);
    browser.stderr.on('data', (of) => { if (process.env.LOG) process.stderr.write(of); });
    const ended = new Promise((r) => browser.on('close', (code, signal) => r(signal ?? String(code))));
    for (const end = Date.now() + 40000; !isOver && browser.exitCode === null && Date.now() < end;) await new Promise((r) => setTimeout(r, 100));
    // Chrome writes to its files a moment behind what it told the page.
    await new Promise((r) => setTimeout(r, 1000));
    browser.kill('SIGTERM');
    const late = killsLate(browser, 20000);
    ends.push(await ended);
    clearTimeout(late);
  }
  server.closeAllConnections();
  server.close();
  const kept = looks(profile);
  await removeProfile(profile);
  return [new Map(all), ends, kept];
}

const env = Object.fromEntries(Object.entries(process.env).filter(([k]) => !/^https?_proxy$/i.test(k)));
const [chrome] = await told((profile, address) => spawn(args.chrome, ['--headless', '--no-sandbox', '--no-first-run', '--no-proxy-server', `--user-data-dir=${profile}`, '--host-resolver-rules=MAP * 127.0.0.1', address], { stdio: ['ignore', 'ignore', 'pipe'], env }));
/* The files are sealed: none has a word that the page wrote. */
const isOpen = (profile) => {
  const dir = join(profile, 'Default', 'Site Storage');
  if (!existsSync(dir)) return 'there are none';
  const files = readdirSync(dir, { recursive: true, withFileTypes: true }).filter((of) => of.isFile());
  return files.some((of) => ['new', 'people'].some((word) => readFileSync(join(of.parentPath, of.name)).includes(Buffer.from(word, 'utf16le'))));
};
const [ours, ends, open] = await told((profile, address) => spawn(args.host, ['--user-data-dir', profile, '--host-resolver-rules', 'MAP * 127.0.0.1', '--disable-solver', '--seed', address], { stdio: ['ignore', 'ignore', 'pipe'], env }), isOpen);
const rows = [...new Set([...chrome.keys(), ...ours.keys()])].map((what) => {
  const [want, got] = [chrome, ours].map((of) => of.get(what));
  return [what, want === got, want === got ? want : `Chrome ${want}, host ${got}`];
});
rows.push(['Chrome said something', chrome.size > 60, `${chrome.size} lines`]);
rows.push(['the files are sealed', open === false, String(open)]);
rows.push(['each session ran to its end', ends.every((of) => of === '0'), ends.join(' ')]);
report(rows);
