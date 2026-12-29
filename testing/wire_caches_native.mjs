// What a page has kept in its caches: on the same page, on the next one, in a frame of another site and behind one, and once the browser was closed and
// started again on the same profile. What this browser does is compared with what Chrome does with the same pages.
//
//   node testing/wire_caches_native.mjs --host <apiclient-host> --chrome <Chrome's binary>
"use strict";
import { spawn } from 'node:child_process';
import { mkdtempSync, readFileSync, readdirSync } from 'node:fs';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { removeProfile } from './chrome_launch.mjs';
import { hostArguments, killsLate, report } from './host_session.mjs';

const args = hostArguments('wire_caches_native.mjs', ['host', 'chrome']);

/* What each page has to do with: `say` a line, and what a cache or all of them have. */
const HELPS = `const told = [], say = (...of) => told.push(of.join(' '));
const at = (host, path) => 'http://' + host + '.localhost:' + location.port + path;
const show = async (r) => !r ? 'none' : [r.type, r.status, r.statusText, r.url, r.redirected, r.body === null, [...r.headers].filter(([name]) => name.startsWith('x-') || name === 'content-type').join(';'), await r.text()].join('|');
const all = async (name) => { const c = await caches.open(name); for (const key of await c.keys()) say(name, key.url, key.mode, [...key.headers], await show(await c.match(key))); };
const fails = async (what, run) => { try { say(what, await run()); } catch (e) { say(what, e.name); } };`;
const READS = `say('names', await caches.keys(), await caches.has('v1'), await caches.has('v2')); await all('v1'); await all('v3');`;
/* The pages of a session by host, name and what they do, one after another; those of FRAMES are in one that says so. */
const SESSIONS = [[
  ['a', 'keeps', `const c = await caches.open('v1');
    await c.put('/text?basic', await fetch('/text?basic'));
    await c.put(at('b', '/text?cors'), await fetch(at('b', '/text?cors')));
    await c.put(at('b', '/text?opaque'), await fetch(at('b', '/text?opaque'), { mode: 'no-cors' }));
    await c.put('/led', await fetch('/moves'));
    await c.put('/made', new Response('made', { status: 201, statusText: 'So', headers: { 'x-a': 'b' } }));
    await c.put('/none', new Response(null));
    await c.put(new Request('/text?basic#x', { headers: { 'x-asked': '1' } }), new Response('two'));
    await c.addAll(['/text?1', '/text?2']);
    say('deletes', await c.delete('/text?1'), await c.delete('/text?1'));
    await (await caches.open('v2')).add('/text?3');
    const old = await caches.open('v2');
    say('drops', await caches.delete('v2'), await caches.delete('v2'));
    await old.put('/late', new Response('late'));
    say('dropped', (await old.keys()).map((of) => of.url), await caches.has('v2'));
    await (await caches.open('v3')).put('/again', await c.match(at('b', '/text?opaque')));
    await fails('missing', () => c.add('/missing'));
    await fails('post', () => c.put(new Request('/x', { method: 'POST' }), new Response('')));
    say('found', await show(await caches.match('/text?nothing', { ignoreSearch: true })), await show(await caches.match('/text?basic')));
    ${READS}`],
  ['a', 'reads', `${READS} document.body.append(Object.assign(document.createElement('iframe'), { src: at('b', '/within') })); await new Promise((r) => addEventListener('message', r));`],
], [
  ['a', 'the next day', `${READS} await (await caches.open('v1')).delete('/made'); await all('v1');`],
  ['b', 'another', 'say(await caches.keys());'],
]];
const FRAMES = {
  within: `say('names', await caches.keys()); await (await caches.open('b in a')).put('/x', new Response('x'));
    document.body.append(Object.assign(document.createElement('iframe'), { src: at('a', '/behind') })); await new Promise((r) => addEventListener('message', r));
    say('names', await caches.keys()); top.postMessage(1, '*');`,
  behind: `say('names', await caches.keys()); await caches.open('a in b in a'); parent.postMessage(1, '*');`,
};

/* What the pages of each session said, as `run` has a browser at an address until `done` holds. */
async function told(run, looks = () => null) {
  const all = [];
  let port, session = 0, isOver = false;
  const page = (name, does, next) => `<!doctype html><title>${name}</title><body><script>${HELPS}
    (async () => { try { ${does} } catch (e) { say('threw', e.name, e.message); }
      await fetch('/told', { method: 'POST', body: JSON.stringify([${JSON.stringify(name)}, told, ${!next}]) }); ${next ? `location = at('${next[0]}', '/${encodeURIComponent(next[1])}');` : ''} })();</script>`;
  const server = createServer((req, res) => {
    const url = new URL(req.url, 'http://x'), name = decodeURIComponent(url.pathname.slice(1));
    const text = (kind, body, more = {}) => { res.writeHead(200, { 'content-type': kind, 'cache-control': 'no-store', ...more }); res.end(body); };
    if (name === 'told') {
      let body = '';
      req.on('data', (of) => { body += of; }).on('end', () => {
        const [who, said, isLast] = JSON.parse(body.replaceAll(port, 'PORT'));
        said.forEach((line, i) => all.push([`${session} ${who} ${i}`, line]));
        res.end();
        isOver ||= isLast && !(who in FRAMES);
      });
      return undefined;
    }
    if (name === 'moves') { res.writeHead(302, { location: '/text?led' }); return res.end(); }
    if (name === 'text') return text('text/plain', `text of ${url.search}`, { 'access-control-allow-origin': '*', 'x-is': 'here', 'access-control-expose-headers': 'x-is' });
    if (FRAMES[name]) return text('text/html', page(name, FRAMES[name], ['b', 'end']).replace(/location = at\('b', '\/end'\);/, ''));
    const pages = SESSIONS[session], place = pages.findIndex((of) => of[1] === name);
    if (place < 0) { res.writeHead(404); return res.end(); }
    return text('text/html', page(name, pages[place][2], pages[place + 1]));
  });
  await new Promise((r) => server.listen(0, '127.0.0.1', r));
  port = String(server.address().port);
  const profile = mkdtempSync(join(tmpdir(), 'caches-')), ends = [];
  for (; session < SESSIONS.length; session++) {
    const [host, name] = SESSIONS[session][0];
    isOver = false;
    const browser = run(profile, `http://${host}.localhost:${port}/${encodeURIComponent(name)}`);
    // Nobody else reads what the browser says, and it waits for that.
    browser.stderr.resume();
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
/* No page is told of the body of an opaque reply, which stands in the profile for the worker of the site: here in two caches. */
const bodies = (profile) => {
  const dir = join(profile, 'Default', 'Site Storage');
  const files = readdirSync(dir, { recursive: true, withFileTypes: true }).filter((of) => of.isFile() && /^\d+$/.test(of.name));
  const all = files.map((of) => readFileSync(join(of.parentPath, of.name)));
  // They are sealed, by 36 bytes more (host/seal).
  return all.some((of) => of.includes('opaque')) ? 'open' : all.filter((of) => of.length === 'text of ?opaque'.length + 36).length;
};
const [ours, ends, kept] = await told((profile, address) => spawn(args.host, ['--user-data-dir', profile, '--host-resolver-rules', 'MAP * 127.0.0.1', '--disable-solver', '--seed', address], { stdio: ['ignore', 'ignore', 'pipe'], env }), bodies);
const rows = [...new Set([...chrome.keys(), ...ours.keys()])].map((what) => {
  const [want, got] = [chrome, ours].map((of) => of.get(what));
  return [what, want === got, want === got ? want : `Chrome ${want}, host ${got}`];
});
rows.push(['Chrome said something', chrome.size > 20, `${chrome.size} lines`]);
rows.push(['the body of an opaque reply is kept', kept === 2, `${kept} times`]);
rows.push(['each session ran to its end', ends.every((of) => of === '0'), ends.join(' ')]);
report(rows);
