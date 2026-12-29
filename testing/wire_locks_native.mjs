// Web Locks among the renderers of a storage key: a page, a shared worker, a window without an opener, frames and workers that go while they have a lock
// or wait for one. What this browser's pages say is compared with what Chrome's say.
//
//   node testing/wire_locks_native.mjs --host <apiclient-host> --chrome <Chrome's binary>
"use strict";
import { createServer } from 'node:http';
import { hostArguments, hostSession, report } from './host_session.mjs';
import { pageOf, pagesBeside } from './pages_beside.mjs';

const args = hostArguments('wire_locks_native.mjs', ['host', 'chrome']);

/* What each of them can do: `takes` has a lock until `frees`, and `list` is what query() says, with a letter for each client. */
const HELPS = `const free = {}, locks = navigator.locks, said = [];
const takes = (name, how = {}, as = name) => new Promise((got) => { locks.request(name, how, (lock) => { got(lock ? lock.name + ' ' + lock.mode : 'none'); if (lock) { said.push(as); return new Promise((r) => { free[as] = r; }); } }).then((v) => { said.push(as + ' is over ' + v); }, (e) => { said.push(as + ' ' + e.name + ': ' + e.message); got('threw'); }); });
const frees = (as) => { free[as]?.('freed'); }; const heard = () => said.splice(0).join(', ');
const list = async () => { const all = await locks.query(), ids = []; const one = ({ name, mode, clientId }) => { if (!ids.includes(clientId)) ids.push(clientId); return name + ' ' + mode + ' ' + 'abcdef'[ids.indexOf(clientId)]; };
  return 'held ' + all.held.map(one) + '; pending ' + all.pending.map(one); };`;
const WAIT = 'const wait = (ms) => new Promise((r) => setTimeout(r, ms)); ';
const WORKER = `${WAIT}${HELPS} const Go = (async () => 0).constructor; const goes = (to) => async ({ data: [id, does] }) => { let is; try { is = await new Go(does)(); } catch (e) { is = e.name + ' ' + e.message; } to.postMessage([id, String(is)]); };
if ('onconnect' in self) self.onconnect = ({ ports: [port] }) => { port.onmessage = goes(port); }; else self.onmessage = goes(self);`;
const ASKS = `const asksOf = (to) => { const waits = []; to.onmessage = ({ data: [id, is] }) => waits[id](is); return (does) => new Promise((r) => { to.postMessage([waits.push(r) - 1, does]); }); };`;

const pages = {
  a: `const shared = new SharedWorker('/w.js'), far = asksOf(shared.port);
say('client', /^[0-9A-F]{32}$/.test((await locks.request('id', () => locks.query())).held[0].clientId));
say('far takes', await far("return takes('x')"), await takes('x', { ifAvailable: true }), await list(), await far('return list()'));
const waits = takes('x'); await wait(100); say('it waits', heard(), await list()); await far("frees('x')"); say('and has it', await waits, heard(), await far('return heard()'));
say('stolen', await far("return takes('x', { steal: true })")); await wait(100); say('of the page', heard(), await list()); frees('x'); say('it stays', await list()); await far("frees('x')"); await wait(50); say('nothing', await list());
say('shared', await takes('s', { mode: 'shared' }), await far("return takes('s', { mode: 'shared' })")); const only = far("return takes('s', {}, 'only')"); await wait(100);
say('behind one that waits', await takes('s', { mode: 'shared', ifAvailable: true }, 's2'), await list()); const third = takes('s', { mode: 'shared' }, 's3'); await wait(100); say('in turn', await list());
frees('s'); await wait(100); say('one is left', await list()); await far("frees('s')"); say('then', await only, await list()); await far("frees('only')"); say('at last', await third); frees('s3'); await wait(50); heard(); await far('return heard()');
await far("return takes('y', { mode: 'shared' })"); const control = new AbortController(); takes('y', { signal: control.signal }); const behind = far("return takes('y', { mode: 'shared' }, 'y2')"); await wait(100); say('waits behind', await list()); control.abort(); await wait(100); say('given up', heard(), await list()); await far("frees('y')"); say('goes on', await behind, await list()); await far("frees('y2')");
say('by its reason', await (async () => { await far("return takes('z')"); const by = new AbortController(); const r = locks.request('z', { signal: by.signal }, () => 1).catch(String); await wait(50); by.abort('why'); return r; })()); await far("frees('z')"); await wait(50); say('empty', await list(), heard());`,
  b: `const shared = new SharedWorker('/w.js'), far = asksOf(shared.port); far('return heard()');
const talk = new BroadcastChannel('talk'), hears = () => new Promise((r) => { talk.onmessage = ({ data }) => r(data); }); let word = hears(); open('/other', '', 'noopener');
say('another window', await word, await takes('w', { ifAvailable: true })); const waits = takes('w'); word = hears(); talk.postMessage('go'); await word; say('it is gone', await waits, heard()); frees('w'); await wait(100); heard();
const frame = document.body.appendChild(document.createElement('iframe')); await new Promise((r) => { frame.onload = r; frame.src = '/frame'; }); say('a frame', await frame.contentWindow.takes('f'), await list()); const next = far("return takes('f')"); await wait(100); say('waits', await list()); frame.remove(); say('goes on', await next, await list()); await far("frees('f')");
const second = document.body.appendChild(document.createElement('iframe')); await new Promise((r) => { second.onload = r; second.src = '/frame'; }); await second.contentWindow.takes('g'); second.contentWindow.takes('h'); await new Promise((r) => { second.onload = r; second.src = '/frame?2'; }); await wait(100); say('another document', await list());
await takes('i'); second.contentWindow.takes('i'); await wait(100); const third = far("return takes('i')"); await wait(100); say('two wait', await list()); second.remove(); await wait(100); frees('i'); say('the frame is passed', await third, await list()); await far("frees('i')");
const own = new Worker('/w.js'), near = asksOf(own); say('a worker', await near("return takes('k')"), await takes('k', { ifAvailable: true }), await near('return list()')); const after = takes('k'); own.terminate(); say('it ended', await after); frees('k');
const box = document.createElement('iframe'); box.sandbox = 'allow-scripts'; const from = new Promise((r) => { onmessage = ({ data }) => r(data); }); box.src = '/box'; document.body.append(box); say('no origin', await from);
await takes('left', {}); locks.request('left', () => 1); await wait(100); await far("takes('left', {}, 'far left')"); await wait(50); say('before it goes', await list());`,
  c: `const shared = new SharedWorker('/w.js'), far = asksOf(shared.port); await wait(300); say('the page before', await list(), await far('return heard()')); await far("frees('far left')");`,
};
const ORDER = Object.keys(pages);
const answers = (name, { text }) => {
  if (name === 'w.js') return text('text/javascript', WORKER);
  if (name === 'frame') return text('text/html', `<script>${WAIT}${HELPS} window.takes = takes;</script>`);
  if (name === 'other') return text('text/html', `<script>${WAIT}${HELPS} (async () => { const talk = new BroadcastChannel('talk'); const got = await takes('w'); talk.onmessage = () => { talk.postMessage('ends'); close(); }; talk.postMessage(got); })()</script>`);
  if (name === 'box') return text('text/html', `<script>(async () => { const all = []; for (const f of [() => navigator.locks.request('a', () => 1), () => navigator.locks.query()]) try { all.push(await f()); } catch (e) { all.push(e.name + ': ' + e.message); } parent.postMessage(all.join(', '), '*'); })()</script>`);
  return text('text/html', pageOf(name, pages[name], { helps: HELPS + ASKS, next: ORDER[ORDER.indexOf(name) + 1] }));
};
const { rows } = await pagesBeside(args, { name: 'locks', first: 'a', last: ORDER.at(-1), headers: [], answers }, 30);
/* A renderer that ends while its page has a lock and a database open, for both of which another page waits. */
const HOLDS = `<script>${WAIT}${HELPS} const r = indexedDB.open('d', 1); r.onsuccess = async () => { await takes('d'); open('/waits', '', 'noopener'); }; r.onupgradeneeded = () => 0;</script>`;
const WAITS = `<script>${WAIT}${HELPS} const tells = (what) => fetch('/' + what, { method: 'POST' }); takes('d').then((is) => tells('lock')); const r = indexedDB.deleteDatabase('d'); r.onblocked = () => tells('blocked'); r.onsuccess = () => tells('deleted');</script>`;
const asked = [], server = createServer((req, res) => {
  if (req.method === 'POST') { asked.push(req.url.slice(1)); return res.end(); }
  res.writeHead(200, { 'content-type': 'text/html' });
  return res.end(req.url === '/holds' ? HOLDS : req.url === '/waits' ? WAITS : '');
});
await new Promise((r) => server.listen(0, '127.0.0.1', r));
const seed = `http://127.0.0.1:${server.address().port}/holds`;
let holds, before;
const ends = setInterval(() => {
  if (before || !holds || !asked.includes('blocked')) return;
  before = asked.join();
  holds.forEach((pid) => process.kill(pid, 'SIGKILL'));
}, 300);
const last = await hostSession(args, seed, { done: () => asked.includes('lock') && asked.includes('deleted'), ms: 30000, extra: ['--disable-popup-blocking', '--disable-solver'], line: (what, of) => { if (what === '@RENDERER' && of.url === seed && of.isVisit) holds = of.pids; } });
clearInterval(ends);
server.close();
rows.push(['the lock and the database of a renderer that ends go to the page that waits', before === 'blocked' && asked.slice(1).sort().join() === 'deleted,lock', `${before} and then ${asked.slice(1)}`]);
report(rows, last);
