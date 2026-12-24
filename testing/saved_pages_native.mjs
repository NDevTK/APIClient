// The engine over pages of the web kept on disk, with nothing leaving the machine. A development build runs each page for a while,
// and the run says at which assert it stopped; the shipped engine runs it, and the text the page then shows is compared with what
// Chrome shows of the same copy, at the same width. Either is left out with its engine.
//
//   node testing/saved_pages_native.mjs --pages <dir> --host <apiclient-host> [--engine-native <qjs-native-none>]
//        [--engine <qjs.cwasm> --chrome <Chrome's binary>] [--only <name,name>] [--seconds <60>]
//   node testing/saved_pages_native.mjs --save <address> --pages <dir> --name <name>
//
// A page is a directory of --pages with an index.json, which names for each address its file, status and type, the page's own
// address first; --save makes one with one visit and fetches what the page's markup and style sheets name. A directory with an
// index.html and the files beside it is a page too. No page is kept in this repository.
//
// A development engine stops at the first property or feature it has not built. Each CSS property it names is renamed in the
// copies, and the page begins again; any other gap that is known is in STOPS below, by its words, with what it says. A stop
// that is not there fails the run, and so does a page that shows other text than Chrome's, but for TEXT's rows.
"use strict";
import { spawn, spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { dirname, extname, join } from 'node:path';
import { launchChrome } from './chrome_launch.mjs';

const args = {};
for (let i = 2; i < process.argv.length; i += 2) args[process.argv[i].replace(/^--/, '')] = process.argv[i + 1];
if (!args.pages || (args.save ? !args.name : !args.host || (args.engine ? !args.chrome : !args['engine-native']))) {
  console.log('usage: node testing/saved_pages_native.mjs --pages <dir> (--save <address> --name <name> | --host <apiclient-host> ' +
              '[--engine-native <qjs-native-none>] [--engine <qjs.cwasm> --chrome <binary>] [--only <names>] [--seconds <60>])');
  process.exit(2);
}

// The stops that are known gaps: words of the assert's message, and what is not built.
const STOPS = [
  ['no canonicalizer: UTS #35', 'canonical locale names (ECMA-402 §6.2.2), which need CLDR\'s alias table'],
  ['current transformation matrix reached an SVG element under another one', 'the transform of an SVG element in an SVG one (SVG 2 §8.2)'],
  ['the agent\'s DOM heap still holds', 'an attribute list of MDN\'s page that nothing frees, counted as the page ends'],
  ['`@container style(', 'style() and scroll-state() container queries (CSS Conditional 5 §6.2 and §6.3)'],
];
// Text a page shows in one of the two only, and why that is no fault: [page, a part of the text, why].
const TEXT = [];
// Heights that differ for a known reason; the row fails until it is gone.
const HEIGHTS = { mdn: 'the content of a multi-column container is laid out in one column (css-multicol-2 §3)' };

const TYPES = {
  '.html': 'text/html; charset=utf-8', '.js': 'text/javascript', '.mjs': 'text/javascript', '.css': 'text/css', '.svg': 'image/svg+xml',
  '.json': 'application/json', '.png': 'image/png', '.jpg': 'image/jpeg', '.webp': 'image/webp', '.avif': 'image/avif',
  '.gif': 'image/gif', '.ico': 'image/x-icon', '.woff2': 'font/woff2', '.woff': 'font/woff',
};

if (args.save) {
  await save(args.save, join(args.pages, args.name));
  process.exit(0);
}

const seconds = Number(args.seconds ?? 60), nap = (ms) => new Promise((r) => setTimeout(r, ms));
const only = args.only?.split(',');
const names = readdirSync(args.pages).filter((n) => ['index.json', 'index.html'].some((f) => existsSync(join(args.pages, n, f))));
let failed = false;
const row = (ok, what, detail) => {
  failed ||= !ok;
  console.log(`  ${ok ? 'PASS' : 'FAIL'} ${what}${detail ? ` (${detail})` : ''}`);
};
const unbuilt = notBuilt();
const named = new Set();
for (const name of names.filter((n) => !only || only.includes(n))) await run(name);
if (named.size) console.log(`  properties a run named beside the ones the source lists as not built: ${[...named].sort().join(' ')}`);
process.exit(failed ? 1 : 0);

/** The properties Chrome has and no table of this checkout's engine names, and those it names with nothing that applies them. */
function notBuilt() {
  const css = new URL('../engine/host/browser/core/css/', import.meta.url), strings = (t) => [...t.matchAll(/"(-?[a-z][a-z0-9-]+)"/g)].map((m) => m[1]);
  const shipped = strings(readFileSync(new URL('css_shipped_property.c', css), 'utf8')), known = new Set();
  for (const f of readdirSync(css).filter((n) => /\.(c|cc|h)$/.test(n) && !n.startsWith('css_shipped_property')))
    strings(readFileSync(new URL(f, css), 'utf8')).forEach((p) => known.add(p));
  const consumers = readFileSync(new URL('css_property_consumer.c', css), 'utf8');
  return new Set([...shipped.filter((p) => !known.has(p)),
                  ...[...consumers.matchAll(/\{ "([a-z0-9-]+)", CSS_CONSUMER_NONE_YET/g)].map((m) => m[1])]);
}

async function run(name) {
  const page = await serve(join(args.pages, name));
  if (args['engine-native']) await stops(name, page);
  if (args.engine) {
    const gone = await engineRun(page, ['--engine', args.engine], true), ours = page.said();
    ends(`${name}, shipped engine`, gone);
    if (ours?.failed) row(false, `${name}: says what it shows`, ours.failed);
    else if (ours) compare(name, ours, await chromeRun(page, ours.width));
    else row(false, `${name}: says what it shows`, `the copy's timer of two seconds did not run in ${4 * seconds} s`);
  }
  page.server.closeAllConnections();
  page.server.close();
}

/** Where the development engine stops, past every property that is not built. */
async function stops(name, page) {
  let gone;
  for (;;) {
    gone = await engineRun(page, ['--engine-native', args['engine-native']], false);
    const more = [...gone.err.matchAll(/a page declares `([^`]+)`/g)].map((m) => m[1]).filter((p) => !unbuilt.has(p));
    if (!more.length) break;
    more.forEach((p) => { unbuilt.add(p); named.add(p); });
  }
  const at = [...new Set([...gone.err.matchAll(/^@WHY (.*)$/gm)].map((m) => words(m[1])))];
  for (const w of at) {
    const known = STOPS.find(([part]) => w.includes(part));
    row(!!known, `${name}: the engine stops`, known?.[1] ?? w.slice(0, 600));
  }
  if (!at.length) ends(name, gone);
}

function ends(name, gone) {
  const lost = [...gone.err.matchAll(/^\[host\] @INSTANCEGONE (.*)$/gm)].map((m) => m[1].slice(0, 300));
  row(!lost.length && gone.code === '0', `${name}: runs ${seconds} s and ends`, `status ${gone.code}; instances lost: ${lost.join(' ') || 'none'}`);
}

function words(line) {
  try { const w = JSON.parse(line); return `${w.reason} [${w.at}]`; } catch { return line; }
}

/** The text each shows that the other does not, whichever order it comes in. */
function compare(name, ours, theirs) {
  const count = (list) => list.reduce((m, t) => m.set(t, (m.get(t) ?? 0) + 1), new Map());
  const a = count(ours.text), b = count(theirs.text);
  const beside = (x, y) => [...x].filter(([t, n]) => n > (y.get(t) ?? 0) && !TEXT.some(([p, part]) => p === name && t.includes(part)))
    .map(([t, n]) => JSON.stringify(t.slice(0, 60)) + (n > 1 ? ` ×${n - (y.get(t) ?? 0)}` : ''));
  const more = beside(a, b), less = beside(b, a), some = (l) => `${l.length}${l.length ? ': ' + l.slice(0, 8).join(' ') : ''}`;
  row(!more.length && !less.length, `${name}: shows the text Chrome shows`,
      `${theirs.text.length} pieces; only ours ${some(more)}; only Chrome's ${some(less)}`);
  row(Math.abs(ours.height - theirs.height) <= theirs.height / 100, `${name}: is as tall as in Chrome, to a hundredth`,
      `${theirs.height} px at ${theirs.width}, ours ${ours.height} at ${ours.width}${HEIGHTS[name] ? `; known: ${HEIGHTS[name]}` : ''}`);
}

/** The person's page tells what it shows, again and again: the last word before the end counts. */
function PROBE() {
  const shown = () => {
    const out = [], walk = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT), range = document.createRange();
    for (let n; (n = walk.nextNode());) {
      const text = n.data.trim().replace(/\s+/g, ' ');
      if (!text || n.parentNode.namespaceURI !== document.body.namespaceURI || /^(SCRIPT|STYLE|NOSCRIPT)$/.test(n.parentNode.nodeName)) continue;
      range.selectNodeContents(n);
      const r = range.getBoundingClientRect();
      let seen = r.width > 0 && r.height > 0 && getComputedStyle(n.parentNode).visibility === 'visible';
      for (let e = n.parentNode; seen && e !== document.body; e = e.parentNode) {
        if (e.offsetHeight === 0 && (/until-found/i.test(e.getAttribute('hidden')) || getComputedStyle(e).overflowY !== 'visible')) seen = false;
      }
      if (seen) out.push(text);
    }
    return out;
  };
  const say = () => {
    if (document.body) {
      let word;
      try {
        word = { width: innerWidth, height: document.documentElement.scrollHeight, text: shown() };
      } catch (e) { word = { width: innerWidth, failed: String(e.stack ?? e) }; }
      fetch('/__shown', { method: 'POST', body: JSON.stringify(word) }).catch(() => {});
    }
    setTimeout(say, 5000);
  };
  setTimeout(say, 2000);
}

async function serve(dir) {
  const kept = existsSync(join(dir, 'index.json')) ? JSON.parse(readFileSync(join(dir, 'index.json'))) : null;
  const first = kept && Object.keys(kept)[0], origin = kept && new URL(first).origin;
  // Another origin's address becomes one of this server's, the longest first, since one can begin another.
  const elsewhere = kept ? Object.keys(kept).filter((u) => !u.startsWith(origin)).sort((x, y) => y.length - x.length) : [];
  // A copy's bytes are not the ones its `integrity` is of.
  const here = (s) => {
    s = s.replace(/(<(?:link|script)\b[^>]*?)\sintegrity=("[^"]*"|'[^']*')/g, '$1');
    for (const u of elsewhere)
      for (const said of [u, u.replace(/&/g, '&amp;'), u.replace(/^https:/, '')]) s = s.split(said).join(`/__at/${kept[u].file}`);
    return kept ? s.split(origin).join('') : s;
  };
  const find = (url) => {
    if (kept) {
      const it = url === '/' ? kept[first] : url.startsWith('/__at/') ? Object.values(kept).find((v) => v.file === url.slice(6))
        : kept[origin + url];
      return it?.status === '200' ? [it.type, readFileSync(join(dir, it.file))] : null;
    }
    const path = decodeURIComponent(new URL(url, 'http://x').pathname).replace(/^\/+|\/+$/g, '') || 'index';
    const file = join(dir, extname(path) ? path : path + '.html');
    return path.includes('..') || !existsSync(file) ? null : [TYPES[extname(file)] ?? 'application/octet-stream', readFileSync(file)];
  };
  let said = null;
  const server = createServer((req, res) => {
    let body = '';
    req.on('data', (d) => { body += d; });
    req.on('end', () => {
      if (req.url === '/__shown') { said = JSON.parse(body); res.writeHead(204); return res.end(); }
      const it = find(req.url);
      if (!it) { res.writeHead(404, { 'Content-Length': 0 }); return res.end(); }
      let [type, bytes] = it;
      if (/html|css|svg|javascript/.test(type)) bytes = here(bytes.toString());
      if (/html|css|svg/.test(type) && unbuilt.size)
        bytes = bytes.replace(new RegExp(`(?<![\\w-])(${[...unbuilt].sort((x, y) => y.length - x.length).join('|')})(?=\\s*[:=])`, 'g'), '--not-built-$1');
      if (req.url === '/') bytes += `<script>(${PROBE})()</script>`;
      res.writeHead(200, { 'Content-Type': type });
      res.end(bytes);
    });
  });
  await new Promise((r) => server.listen(0, '127.0.0.1', r));
  return { server, port: server.address().port, told: () => said !== null, said: () => { const s = said; said = null; return s; } };
}

/** The engine on the page for the run's seconds, for four times as long where the page has to `tell` first, or until an instance
    ends: what it wrote and how it ended. */
async function engineRun(page, engine, tell) {
  const profile = mkdtempSync(join(tmpdir(), 'saved-pages-'));
  const net = join(dirname(args.host), 'apiclient-net-process'), env = { ...process.env };
  for (const k of Object.keys(env)) if (/^https?_proxy$/i.test(k)) delete env[k];
  const host = spawn(args.host, [...engine, '--net-process', net, '--user-data-dir', profile,
                                 '--host-resolver-rules', 'MAP * 127.0.0.1', '--seed', `http://127.0.0.1:${page.port}/`],
                     { stdio: ['ignore', 'ignore', 'pipe'], env });
  let err = '', code = null;
  host.stderr.on('data', (d) => { err += d; });
  const ended = new Promise((r) => host.on('close', (c, sig) => r(code = sig ?? String(c))));
  const t = Date.now(), over = () => Date.now() - t > seconds * 1000 * (tell && !page.told() ? 4 : 1);
  while (code === null && !over() && !err.includes('@INSTANCEGONE')) await nap(100);
  if (code === null) host.kill('SIGTERM');
  const kill = setTimeout(() => host.kill('SIGKILL'), 120000);
  await ended;
  clearTimeout(kill);
  rmSync(profile, { recursive: true, force: true });
  return { err, code };
}

/** The copy in Chrome, its window as wide as the page was in ours. */
async function chromeRun(page, width) {
  const c = launchChrome(args.chrome, `http://127.0.0.1:${page.port}/`,
                         ['--host-resolver-rules=MAP * 127.0.0.1', '--no-proxy-server', `--window-size=${width},860`, '--window-position=0,0']);
  let said = null;
  for (const end = Date.now() + 20000; Date.now() < end;) { await nap(500); said = page.said() ?? said; }
  await c.stop();
  if (!said) throw new Error('the copy said nothing in Chrome');
  return said;
}

async function save(address, dir) {
  mkdirSync(dir, { recursive: true });
  const kept = {};
  const UA = 'Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/159.0.0.0 Safari/537.36';
  const get = async (u) => {
    if (kept[u]) return;
    const file = createHash('sha256').update(u).digest('hex').slice(0, 16);
    kept[u] = { file, status: '0', type: '' };
    const r = spawnSync('curl', ['-sL', '--compressed', '--max-time', '40', '-A', UA, '-o', join(dir, file), '-w', '%{http_code}\t%{content_type}', u],
                        { encoding: 'utf8' });
    [kept[u].status, kept[u].type] = r.stdout.split('\t');
  };
  const read = (u) => readFileSync(join(dir, kept[u].file), 'utf8');
  const plain = (s) => s.replace(/&amp;/g, '&');
  await get(address);
  for (const [tag] of read(address).matchAll(/<(?:script|link|img)\b[^>]*>/g)) {
    const at = /\b(?:src|href)="([^"]+)"/.exec(tag);
    if (at && !at[1].startsWith('data:') && !/rel="(canonical|alternate|search|dns-prefetch|preconnect)/.test(tag))
      await get(new URL(plain(at[1]), address).href);
  }
  for (const u of Object.keys(kept).filter((k) => /css/.test(kept[k].type)))
    for (const [, at] of read(u).matchAll(/url\(["']?([^"')]+)/g)) if (!/^(data:|#)/.test(at)) await get(new URL(at, u).href);
  writeFileSync(join(dir, 'index.json'), JSON.stringify(kept, null, 1));
  console.log(`${dir}: ${Object.keys(kept).length} addresses`);
}
