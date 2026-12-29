// What a profile has of the service workers of a site whose browser ended in the middle of their work, against real Chrome's: one is killed while a
// worker installs beside another that serves the site, one is told to end while an event of a worker goes on, and after each the browser starts on the
// same profile. apiclient-host does so with its solver and without.
//
//   node testing/wire_workers_kept_native.mjs --chrome <binary> --host <apiclient-host>
"use strict";
import { spawn } from 'node:child_process';
import { mkdtempSync } from 'node:fs';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { removeProfile } from './chrome_launch.mjs';
import { hostArguments, killsLate, report } from './host_session.mjs';

const args = hostArguments('wire_workers_kept_native.mjs', ['chrome', 'host']);

/* A worker keeps a file in a cache of its name as it installs. That of /slow/ is not through with it in the first session. */
const worker = (name, isSlow) => `const tells = (what) => fetch('/said?' + encodeURIComponent(what));
oninstall = (e) => e.waitUntil((async () => { const c = await caches.open('${name}'); await c.put('/kept', new Response('kept by ${name}')); ${isSlow ? "await tells('it installs'); await new Promise(() => 0);" : 'await skipWaiting();'} })());
onactivate = (e) => e.waitUntil(clients.claim());
onfetch = (e) => { if (e.request.url.endsWith('/kept')) e.respondWith(caches.match('/kept', { cacheName: '${name}' })); };
onmessage = (e) => e.waitUntil(tells('an event begins').then(() => new Promise(() => 0)));`;

const PAGE = `<!doctype html><title>kept</title><script>
const said = [], says = (...of) => said.push(of.join(' ')), wait = (ms) => new Promise((r) => setTimeout(r, ms)), session = SESSION, all = navigator.serviceWorker;
const state = (of) => ['installing', 'waiting', 'active'].map((name) => of[name] ? name + ':' + of[name].state : '').join(' ').trim();
const lists = async (when) => { const found = await all.getRegistrations(); for (const of of found.sort((a, b) => a.scope < b.scope ? -1 : 1)) says(when, new URL(of.scope).pathname, state(of)); says(when, found.length, 'caches', (await caches.keys()).sort()); };
const takes = async (name) => { const of = await all.register('/' + name + '.js', { scope: '/' + name + '/' }); while (of.active?.state !== 'activated') await wait(20); return of; };
const frame = async (name) => { const f = document.createElement('iframe'); f.src = '/' + name + '/frame'; await new Promise((r) => { f.onload = r; document.body.append(f); }); return (await f.contentWindow.fetch('/kept')).text(); };
onload = async () => {
  // A host without a window goes on as long as something is on its way.
  if (session < 2) fetch('/never').catch(() => 0);
  await lists('at first');
  if (session === 0) { await takes('old'); says('served', await frame('old')); await lists('then'); await fetch('/lines', { method: 'POST', body: JSON.stringify(said) }); return all.register('/slow.js', { scope: '/slow/' }); }
  if (session === 1) { says('served', await frame('old')); await takes('slow'); says('served', await frame('slow')); await lists('then'); }
  if (session === 2) for (const name of ['old', 'slow']) says('served', await frame(name));
  await fetch('/lines', { method: 'POST', body: JSON.stringify(said) });
  if (session === 1) (await all.getRegistration('/old/')).active.postMessage('go on');
  else fetch('/said?through');
};
</script>`;

/* What each session waits for, and how it ends. */
const SESSIONS = [['it installs', 'SIGKILL'], ['an event begins', 'SIGTERM'], ['through', 'SIGTERM']];

async function told(run) {
  const all = new Map(), heard = new Set(), ends = [];
  let session = 0;
  const server = createServer((req, res) => {
    const { pathname, search } = new URL(req.url, 'http://x');
    const sends = (type, body) => res.writeHead(200, { 'content-type': type, 'cache-control': 'no-store' }).end(body);
    if (pathname === '/') return sends('text/html', PAGE.replace('SESSION', session));
    if (pathname === '/said') { heard.add(`${session} ${decodeURIComponent(search.slice(1))}`); return sends('text/plain', ''); }
    if (pathname === '/old.js' || pathname === '/slow.js') return sends('text/javascript', worker(pathname.slice(1, -3), pathname === '/slow.js' && session === 0));
    if (pathname.endsWith('/frame')) return sends('text/html', '<!doctype html>a frame');
    if (pathname === '/never') return undefined;
    if (pathname !== '/lines') return res.writeHead(404).end('the server');
    let body = '';
    req.on('data', (d) => { body += d; }).on('end', () => { JSON.parse(body).forEach((line, i) => all.set(`${session} ${i}`, line)); sends('text/plain', ''); });
    return undefined;
  });
  await new Promise((r) => server.listen(0, '127.0.0.1', r));
  const address = `http://a.localhost:${server.address().port}/`, profile = mkdtempSync(join(tmpdir(), 'workers-kept-'));
  for (const [last, signal] of SESSIONS) {
    const browser = run(profile, address), ended = new Promise((r) => browser.on('close', (code, by) => r(by ?? String(code)))), wanted = `${session} ${last}`;
    // Nobody else reads what the browser says, and it waits for that.
    browser.stderr.resume();
    for (const end = Date.now() + 30000; !heard.has(wanted) && browser.exitCode === null && Date.now() < end;) await new Promise((r) => setTimeout(r, 50));
    // Chrome writes to its files a moment behind what it told the page.
    await new Promise((r) => setTimeout(r, 1000));
    const begun = Date.now();
    browser.kill(signal);
    const late = killsLate(browser, 20000);
    ends.push([await ended, heard.has(wanted), Date.now() - begun]);
    clearTimeout(late);
    session += 1;
  }
  server.closeAllConnections();
  server.close();
  await removeProfile(profile);
  return [all, ends];
}

const env = Object.fromEntries(Object.entries(process.env).filter(([k]) => !/^https?_proxy$/i.test(k))), stdio = ['ignore', 'ignore', 'pipe'];
const [chrome, theirs] = await told((profile, address) => spawn(args.chrome, ['--headless', '--no-sandbox', '--no-first-run', '--no-proxy-server', `--user-data-dir=${profile}`, '--host-resolver-rules=MAP * 127.0.0.1', address], { stdio, env }));
const rows = [['Chrome said something in each session', chrome.size > 8 && theirs.every((of) => of[1]), `${chrome.size} lines, ${theirs.map((of) => of[0]).join(' ')}`]];
for (const [word, more] of [['with a solver', []], ['without a solver', ['--disable-solver']]]) {
  const [ours, ends] = await told((profile, address) => spawn(args.host, ['--user-data-dir', profile, '--host-resolver-rules', 'MAP * 127.0.0.1', ...more, '--seed', address], { stdio, env }));
  for (const what of new Set([...chrome.keys(), ...ours.keys()])) {
    const [want, got] = [chrome, ours].map((of) => of.get(what));
    rows.push([`${word}: ${what}`, want === got, want === got ? want : `Chrome ${want}, host ${got}`]);
  }
  rows.push([`${word}: each session came to its end, and ended when it was told to`, ends.every((of) => of[1]) && ends.map((of) => of[0]).join(' ') === 'SIGKILL 0 0', ends.map((of) => of.join(' ')).join(', ')]);
}
report(rows);
