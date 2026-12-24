// Where a page goes by itself, and what it finds of what pages before it left: apiclient-host --scripted-window visits loopback pages
// that navigate, reload and go back, and the server compares the headers of each navigation with what real Chrome sends for the
// same acts. Then one page writes a cookie, both storages and its history state, goes to another that reads them, and the report of
// that one is compared.
//
//   node testing/navigation_native.mjs --host <apiclient-host> [--log <file>]
"use strict";
import { spawn } from 'node:child_process';
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { hostArguments, report } from './host_session.mjs';

const args = hostArguments('navigation_native.mjs', ['host'], ' [--log <file>]');

const later = (act) => `<script>onload = () => setTimeout(() => { ${act} }, 300)</script>`;
const PAGES = {
  '/x': () => '<title>x</title>',
  '/start': (port) => later(`location = 'http://b.localhost:${port}/b1'`),
  '/b1': () => '<title>b1</title>',
  '/goesback': () => later('history.back()'),
  '/again': () => `<script>if (!sessionStorage.again) { sessionStorage.again = 1; onload = () => setTimeout(() => location.reload(), 300); }</script>`,
  '/form': () => '<form action=/end method=post id=f><input name=k value="v w"></form><script>f.submit()</script>',
  '/end': () => '<title>end</title>',
  '/nothing': () => later(`location = '/n204'`),
  '/window': () => `<a target=_blank href=/popped id=a>a</a>${later(`a.click(); location = 'data:text/html,x'`)}`,
  '/file': () => later(`location = '/attached'`),
  '/late': () => `<script>onload = () => setTimeout(() => { location = '/never' }, 400)</script>`,
  '/slow': () => '<title>slow</title>',
  '/policy': (port) => later(`location = 'http://b.localhost:${port}/b2'`),
  '/b2': () => '<title>b2</title>',
  '/keeps': () => `<title>keeps</title><script>
    document.cookie = 'kept=1; path=/'; localStorage.l = 'local'; sessionStorage.s = 'session'; localStorage.gone = 1; delete localStorage.gone;
    onload = () => setTimeout(() => { history.pushState({ n: 1 }, '', '/kept?1'); history.replaceState({ n: 2 }, ''); location = '/reads'; }, 300);
  </script>`,
  '/kept?1': () => `<script>fetch('/state?' + [history.state.n, document.referrer])</script>`,
  '/reads': () => `<title>reads</title><script>
    fetch('/says', { headers: { 'x-says': [navigator.userAgent, navigator.languages.map((of, i) => i ? of + ';q=0.' + (10 - i) : of)].join('|') } });
    fetch('/read?' + [document.cookie.includes('kept=1'), localStorage.l, sessionStorage.s, localStorage.gone, document.referrer.split('/')[3], history.length]);
  </script>`,
};

// As Chrome 159.0.8154.112 sends them, headed, from a fresh profile, for the same acts: `|` between the parts, `-` for a header that
// is not there, and the port as `*`.
const EXPECTED = [
  'GET b.localhost/x|none|?1|-|-|-|-|-',
  'GET a.localhost/start|none|?1|-|-|-|-|-',
  'GET b.localhost/b1|cross-site|-|http://a.localhost:*/|-|lax=1|-|-',
  'GET b.localhost/b1|cross-site|?1|http://a.localhost:*/|max-age=0|lax=1|-|-',
  'GET a.localhost/x|none|?1|-|-|strict=1; lax=1|-|-',
  'GET b.localhost/b1|cross-site|?1|http://a.localhost:*/|-|lax=1|-|-',
  'GET a.localhost/goesback|none|?1|-|-|strict=1; lax=1|-|-',
  'GET b.localhost/b1|cross-site|?1|http://a.localhost:*/|-|lax=1|-|-',
  'GET a.localhost/again|none|?1|-|-|strict=1; lax=1|-|-',
  'GET a.localhost/again|same-origin|-|http://a.localhost:*/again|max-age=0|strict=1; lax=1|-|-',
  'GET a.localhost/form|none|?1|-|-|strict=1; lax=1|-|-',
  'POST a.localhost/end|same-origin|-|http://a.localhost:*/form|max-age=0|strict=1; lax=1|http://a.localhost:*|application/x-www-form-urlencoded',
  'GET a.localhost/nothing|none|?1|-|-|strict=1; lax=1|-|-',
  'GET a.localhost/n204|same-origin|-|http://a.localhost:*/nothing|-|strict=1; lax=1|-|-',
  'GET a.localhost/window|none|?1|-|-|strict=1; lax=1|-|-',
  'GET a.localhost/file|none|?1|-|-|strict=1; lax=1|-|-',
  'GET a.localhost/attached|same-origin|-|http://a.localhost:*/file|-|strict=1; lax=1|-|-',
  'GET a.localhost/late|none|?1|-|-|strict=1; lax=1|-|-',
  'GET b.localhost/slow|none|?1|-|-|strict=1; lax=1|-|-',
  'GET a.localhost/policy|none|?1|-|-|strict=1; lax=1|-|-',
  'GET b.localhost/b2|cross-site|-|-|-|lax=1|-|-',
];

const navigations = [], reads = [];
let says = ['nothing', ''];
const server = createServer(async (req, res) => {
  let body = '';
  for await (const chunk of req) body += chunk;
  const of = (name) => req.headers[name] ?? '-';
  const what = `${req.method} ${req.headers.host.split(':')[0]}${req.url}`;
  if (/^\/(read|state)\?/.test(req.url)) reads.push(req.url);
  if (of('sec-fetch-dest') === 'document' && !/\/(keeps|kept|reads)/.test(req.url)) {
    const parts = ['sec-fetch-site', 'sec-fetch-user', 'referer', 'cache-control', 'cookie', 'origin', 'content-type'];
    navigations.push([what, ...parts.map(of)].join('|').replaceAll(String(server.address().port), '*'));
  }
  if (body) reads.push(body);
  if (req.url === '/says') says = [of('x-says'), `${of('user-agent')}|${of('accept-language')}`];
  const page = PAGES[req.url]?.(server.address().port);
  const headers = { 'Content-Type': 'text/html', 'Cache-Control': 'no-store', 'Set-Cookie': ['strict=1; SameSite=Strict', 'lax=1; SameSite=Lax'] };
  if (req.url === '/attached') headers['Content-Disposition'] = 'attachment; filename=a';
  if (req.url === '/policy') headers['Referrer-Policy'] = 'no-referrer';
  const answer = () => { res.writeHead(req.url === '/n204' ? 204 : 200, headers); res.end(page ?? ''); };
  if (req.url === '/slow') setTimeout(answer, 1500);
  else answer();
});
await new Promise((r) => server.listen(0, '127.0.0.1', r));
const port = server.address().port;

const dir = mkdtempSync(join(tmpdir(), 'window-'));
// A cell of the window's text is 12 pixels wide and 22 high (host/src/screen.rs).
const click = (column) => [`move ${column * 12 + 6} 33`, 'press', 'release'];
const BACK = click(2), RELOAD = click(10);
const type = (address) => [...click(40), ...[...address].map((c) => `key ${c} Unidentified 0 ${c}`), 'key Enter Enter 13'];
const at = (site, path) => type(`http://${site}.localhost:${port}${path}`);
const WAIT = 'wait 4000';
const ACTS = [
  WAIT, ...at('a', '/start'), WAIT, WAIT, ...RELOAD, WAIT, ...at('a', '/x'), WAIT, ...BACK, WAIT, ...at('a', '/goesback'), WAIT, WAIT,
  ...at('a', '/again'), WAIT, WAIT, ...at('a', '/form'), WAIT, WAIT, ...at('a', '/nothing'), WAIT, WAIT, ...at('a', '/window'), WAIT,
  ...at('a', '/file'), WAIT, WAIT, ...at('a', '/late'), 'wait 300', ...at('b', '/slow'), WAIT, ...at('a', '/policy'), WAIT, WAIT,
  ...at('a', '/keeps'), WAIT, WAIT, ...BACK, WAIT, 'close',
];
const script = join(dir, 'script');
writeFileSync(script, ACTS.join('\n') + '\n');
const env = Object.fromEntries(Object.entries(process.env).filter(([k]) => !/^https?_proxy$/i.test(k)));
const host = spawn(args.host, ['--user-data-dir', join(dir, 'profile'), '--host-resolver-rules', 'MAP * 127.0.0.1', '--scripted-window', script,
                               '--seed', `http://b.localhost:${port}/x`], { stdio: ['ignore', 'pipe', 'pipe'], env });
let text = '';
host.stdout.on('data', (d) => { text += d; });
host.stderr.on('data', (d) => { text += d; });
// A backstop: a session that has not ended by then is stopped, and its status says so.
const stop = setTimeout(() => host.kill('SIGKILL'), 240000);
const code = await new Promise((r) => host.on('close', (c, signal) => r(signal ?? String(c))));
clearTimeout(stop);
server.close();
rmSync(dir, { recursive: true, force: true });
if (args.log) writeFileSync(args.log, text);

// Each expected one behind the one before it; what is passed over is one that Chrome does not send.
let next = 0;
const others = [];
const rows = EXPECTED.map((of) => {
  const at = navigations.indexOf(of, next);
  if (at < 0) return [of.split('|')[0], false, `not ${of}`];
  others.push(...navigations.slice(next, at));
  next = at + 1;
  return [of.split('|')[0], true, of];
});
others.push(...navigations.slice(next));
const stays = text.split('\n').filter((l) => l.startsWith('[host] @STAYS')).length;
report([
  ...rows,
  ['no other navigation left', others.length === 0, others.join(', ') || 'none'],
  ['a form sends its fields', reads.includes('k=v+w'), reads.join(' ')],
  ['a page finds the cookie and the items that one before it left', reads.includes('/read?true,local,session,,kept?1,' + reads.find((r) => r.startsWith('/read'))?.split(',').pop()), reads.join(' ')],
  ['a page is told of the browser what its requests say', says[0] === says[1], says.join(' and ')],
  ['an entry has its state again', reads.some((r) => r.startsWith('/state?2,')), reads.join(' ')],
  ['a page opens no window and no data: address by itself', stays === 2, `${stays} stayed`],
], { code, text });
