// SharedWorkers that documents of several renderers have: two tabs, frames of another site and one behind it, and the next page. What each of them hears, and
// what the server is asked with which headers, is compared with what Chrome does with the same pages. Beside the visit the solver runs the same, for which
// nothing is sent, and finds what the worker does by a name of the window that this one has not.
//
//   node testing/wire_shared_workers_native.mjs --host <apiclient-host> --chrome <Chrome's binary>
"use strict";
import { spawn } from 'node:child_process';
import { mkdtempSync } from 'node:fs';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { removeProfile } from './chrome_launch.mjs';
import { hostArguments, killsLate, report } from './host_session.mjs';

const args = hostArguments('wire_shared_workers_native.mjs', ['host', 'chrome']);

const HELPS = `const told = [], say = (...of) => told.push(of.join(' '));
const at = (host, path) => 'http://' + host + '.localhost:' + location.port + path;
const wait = (ms) => new Promise((r) => setTimeout(r, ms));
/* A worker that \`next\` gives what it says, one after the other, or that it failed. */
const has = (url, options) => {
  const worker = new SharedWorker(url, options), heard = [], waits = [];
  const comes = (of) => waits.length ? waits.shift()(of) : heard.push(of);
  worker.port.onmessage = (e) => comes(typeof e.data === 'string' ? e.data : JSON.stringify(e.data));
  worker.onerror = (e) => comes([e.constructor.name, e.message, e.lineno].join());
  const next = (ms = 5000) => heard.length ? Promise.resolve(heard.shift()) : Promise.race([new Promise((r) => waits.push(r)), wait(ms).then(() => 'nothing')]);
  return { worker, next, asks: (of) => { worker.port.postMessage(of); return next(); } };
};
const inFrame = (src) => { const frame = document.body.appendChild(document.createElement('iframe')); frame.src = src; return new Promise((r) => addEventListener('message', () => r(frame), { once: true })); };`;

/* What each page does, by its host and its name. */
const PAGES = {
  a: `const one = has('/worker.js?a', 'one');
    say('first', await one.next(), await one.asks('hi'));
    say('fetches', await one.asks('fetch'));
    say('is named', await one.asks({ by: name }));
    const again = has('/worker.js?a', 'one'), other = has('/worker.js?a', 'other');
    say('again', await again.next(), await other.next());
    one.worker.port.postMessage('keep');
    say('kept', await one.next());
    open('/tab', '_blank', 'noopener');
    say('from the tab', await one.next());
    say('that is gone', await one.next(), await has('/worker.js?a', 'one').next());
    const channel = new MessageChannel();
    one.worker.port.postMessage('take', [channel.port1]);
    say('by a port', await new Promise((r) => { channel.port2.onmessage = (e) => r(e.data); }));
    const bytes = new Uint8Array([1, 2, 3]).buffer;
    const throws = has('/throws.js');
    say('throws', ...[await throws.next(), await throws.next()].sort());
    say('bytes', await new Promise((r) => { one.worker.port.onmessage = (e) => r([...new Uint8Array(e.data)].join() + ' ' + bytes.byteLength); one.worker.port.postMessage(bytes, [bytes]); }));
    await inFrame(at('b', '/within'));
    for (const [what, url, options] of [['missing', '/missing.js'], ['refused type', '/worker.js?a', { name: 'one', type: 'module' }],
      ['refused credentials', '/worker.js?a', { name: 'one', credentials: 'omit' }], ['module', '/module.js', { type: 'module' }], ['module without', '/module.js?omit', { type: 'module', credentials: 'omit' }],
      ['none', '/worker.js?none', { sameSiteCookies: 'none' }], ['data', 'data:text/javascript,' + encodeURIComponent('onconnect = (e) => e.source.postMessage(origin + isSecureContext)')],
      ['blob', URL.createObjectURL(new Blob(["onconnect = (e) => fetch(origin + '/api?blob').then((r) => e.source.postMessage('fetched ' + r.status + ' ' + origin))"]))]])
      say(what, await has(url, options).next());
    /* It does nothing while the page is behind another one. */
    one.worker.port.postMessage('counts');
    await wait(300);`,
  tab: `const it = has('/worker.js?a', 'one');
    say('tab', await it.next(), await it.asks('others'));
    await wait(200);
    it.worker.port.postMessage('leaves');
    setTimeout(close, 300);`,
  within: `const it = has('/worker.js?a', 'one');
    say('within', await it.next(), await it.asks('fetch'));
    try { new SharedWorker('/worker.js?a', { sameSiteCookies: 'all' }); say('has cookies'); } catch (e) { say(e.name, e.message); }
    await inFrame(at('a', '/behind'));
    parent.postMessage(1, '*');`,
  behind: `const it = has('/worker.js?a', 'one');
    say('behind', await it.next(), await it.asks('fetch'));
    parent.postMessage(1, '*');`,
  next: `await wait(1500);
    const it = has('/worker.js?a', 'one');
    say('next', await it.next(), await it.asks('ticks'));
    const frame = await inFrame('/inner');
    say('of a frame that is gone', await has('/worker.js?a', 'inner').next());
    frame.remove();
    await wait(300);
    say('its next one', await has('/worker.js?a', 'of the frame').next());`,
  inner: `say('inner', await has('/worker.js?a', 'of the frame').next(), await has('/missing.js?inner').next()); parent.postMessage(1, '*');`,
  policy: `say('own', await has('/worker.js?policy').asks('fetch'));
    say('its page has it', await has(URL.createObjectURL(new Blob(["onconnect = (e) => fetch(origin + '/api?blocked').then(() => e.source.postMessage('fetched'), () => e.source.postMessage('refused'))"]))).next());
    say('elsewhere', await has('data:text/javascript,1').next(500));`,
};
/* Those that a tab shows, one after the other, each at the site \`a\`. */
const ORDER = ['a', 'next', 'policy'];
const SCRIPTS = {
  'worker.js': `let n = 0, kept = [], fetched = 0, count = 0;
    onconnect = (e) => {
      const port = e.source;
      port.postMessage('connected ' + ++n + ' ' + name);
      port.onmessage = async ({ data, ports }) => {
        if (data === 'keep') { kept.push(port); port.postMessage('is kept'); }
        else if (data === 'others') { kept.forEach((of) => of.postMessage('says the tab')); port.postMessage('said it'); }
        else if (data === 'leaves') setTimeout(() => kept.forEach((of) => of.postMessage('it left')), 1500);
        else if (data.by === 'admin') fetch('/hidden?by=worker');
        else if (data === 'counts') setInterval(() => count++, 20);
        else if (data === 'ticks') port.postMessage(count > 10 && count < 60 ? 'counted' : 'counted ' + count);
        else if (data === 'take') ports[0].postMessage('taken');
        else if (data instanceof ArrayBuffer) port.postMessage(data, [data]);
        else if (data === 'fetch') { const r = await fetch('/api?' + ++fetched + location.search.slice(1), { method: 'POST', body: 'x' }); port.postMessage('fetched ' + r.status); }
        else port.postMessage('had ' + (data.by ?? data));
      };
    };`,
  'throws.js': `onconnect = (e) => e.source.postMessage('goes on'); throw new Error('its own');`,
  'module.js': `import './dependency.js'; onconnect = (e) => e.source.postMessage(['module', self.dependency, import.meta.url.split('/').pop()].join());`,
  'dependency.js': 'self.dependency = 1;',
};

/* What the pages said and the server was asked, as \`run\` has a browser at an address until all of them did. */
async function told(run, isDone = async () => {}) {
  const all = new Map(), asked = [];
  let port, isOver = false;
  const page = (name) => {
    const next = ORDER[ORDER.indexOf(name) + 1];
    return `<!doctype html><title>${name}</title><body><script>${HELPS}
      (async () => { try { ${PAGES[name]} } catch (e) { say('threw', e.name, e.message); }
        await fetch('/told', { method: 'POST', body: JSON.stringify([${JSON.stringify(name)}, told]) }); ${ORDER.includes(name) && next ? `location = '/${next}';` : ''} })();</script>`;
  };
  const server = createServer((req, res) => {
    const url = new URL(req.url, 'http://x'), name = url.pathname.slice(1), of = req.headers;
    const text = (kind, body, more = {}) => { res.writeHead(200, { 'content-type': kind, 'cache-control': 'no-store', ...more }); res.end(body); };
    if (name === 'told') {
      let body = '';
      return void req.on('data', (part) => { body += part; }).on('end', () => {
        const [who, said] = JSON.parse(body.replaceAll(port, 'PORT').replaceAll(/PORT\/[0-9a-f-]{36}/g, 'PORT/UUID'));
        said.forEach((line, i) => all.set(`${who} ${i}`, line));
        res.end();
        isOver ||= who === ORDER.at(-1);
      });
    }
    if (name !== 'favicon.ico') {
      const said = ['sec-fetch-dest', 'sec-fetch-mode', 'sec-fetch-site', 'referer', 'origin', 'cookie', 'accept'].map((of_) => `${of_}=${of[of_] ?? '-'}`);
      asked.push(`${req.method} ${of.host} ${req.url} ${said.join(' ')}`.replaceAll(port, 'PORT').replaceAll(/PORT\/[0-9a-f-]{36}/g, 'PORT/UUID'));
    }
    if (SCRIPTS[name]) return text('text/javascript', SCRIPTS[name]);
    const cookies = ['lax=1; SameSite=Lax', 'strict=1; SameSite=Strict', 'plain=1'];
    if (PAGES[name]) return text('text/html', page(name), { 'set-cookie': cookies, ...(name === 'policy' && { 'content-security-policy': "connect-src 'self'/told; worker-src 'self' blob:".replace("'self'/told", `http://a.localhost:${port}/told`) }) });
    res.writeHead(name === 'api' ? 200 : 404);
    return res.end();
  });
  await new Promise((r) => server.listen(0, '127.0.0.1', r));
  port = String(server.address().port);
  const profile = mkdtempSync(join(tmpdir(), 'shared-workers-'));
  const browser = run(profile, `http://a.localhost:${port}/a`);
  const ended = new Promise((r) => browser.on('close', (code, signal) => r(signal ?? String(code))));
  for (const end = Date.now() + 60000; !isOver && browser.exitCode === null && Date.now() < end;) await new Promise((r) => setTimeout(r, 100));
  await isDone(browser);
  browser.kill('SIGTERM');
  const late = killsLate(browser, 20000);
  const end = await ended;
  clearTimeout(late);
  server.closeAllConnections();
  server.close();
  await removeProfile(profile);
  return [all, asked.sort(), end];
}

const env = Object.fromEntries(Object.entries(process.env).filter(([k]) => !/^https?_proxy$/i.test(k)));
const MAPS = 'MAP * 127.0.0.1';
const [chrome, wanted] = await told((profile, address) => spawn(args.chrome, ['--headless', '--no-sandbox', '--no-first-run', '--no-proxy-server', '--disable-popup-blocking', `--user-data-dir=${profile}`, `--host-resolver-rules=${MAPS}`, address], { stdio: ['ignore', 'ignore', 'pipe'], env }));
/* What the solver says, until it said what it is asked for: how long that takes is the machine's. */
const HIDDEN = '/hidden?by=worker';
let said = '';
const isSolved = async () => { for (const end = Date.now() + 90000; !said.includes(HIDDEN) && Date.now() < end;) await new Promise((r) => setTimeout(r, 500)); };
const [ours, asked, end] = await told((profile, address) => spawn(args.host, ['--user-data-dir', profile, '--disable-popup-blocking', '--host-resolver-rules', MAPS, '--seed', address], { stdio: ['ignore', 'ignore', 'pipe'], env }).on('spawn', function () { this.stderr.on('data', (of) => { said += of; }); }), isSolved);
const rows = [...new Set([...chrome.keys(), ...ours.keys()])].map((what) => {
  const [want, got] = [chrome, ours].map((of) => of.get(what));
  return [what, want === got, want === got ? want : `Chrome ${want}, host ${got}`];
});
/* Each request once more than the other has it. */
const more = (a, b) => { const rest = [...b]; return a.filter((of) => { const i = rest.indexOf(of); if (i >= 0) rest.splice(i, 1); return i < 0; }); };
rows.push(['Chrome said something', chrome.size > 20, `${chrome.size} lines, ${wanted.length} requests`]);
for (const of of more(wanted, asked)) rows.push(['a request of Chrome\'s', false, of]);
for (const of of more(asked, wanted)) rows.push(['a request that Chrome does not make', false, of]);
const records = said.split('\n').filter((line) => line.startsWith('[host] @RECORD ')).map((line) => JSON.parse(line.slice(15)));
const hidden = records.find((of) => of.resolved?.includes(HIDDEN));
rows.push(['the solver finds what the worker does by another name', hidden?.provenance === 'Derived', JSON.stringify(hidden ?? null)]);
const broke = said.split('\n').filter((line) => /@(SOLVER|PAGE|WORKER|FRAME)GONE/.test(line));
rows.push(['no renderer ended', broke.length === 0, broke.join(' ')]);
rows.push(['the host ran to its end', end === '0', end]);
report(rows);
