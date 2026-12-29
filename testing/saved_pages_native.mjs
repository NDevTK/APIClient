// The browser over pages of the web kept on disk, with nothing leaving the machine: each page is visited for a while, and the row
// says what the solver found on it, what it came to that is not built, what its scripts threw, and whether its renderer lived.
//
//   node testing/saved_pages_native.mjs --pages <dir> --host <apiclient-host> [--only <name,name>] [--seconds <60>]
//   node testing/saved_pages_native.mjs --save <address> --pages <dir> --name <name>
//
// A page is a directory of --pages with an index.json, which names for each address its file, status and type, the page's own
// address first; --save makes one with one visit and fetches what the page's markup and style sheets name. A directory with an
// index.html and the files beside it is a page too. No page is kept in this repository.
"use strict";
import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { extname, join } from 'node:path';
import { hostArguments, hostSession, report } from './host_session.mjs';
import { solverResult } from './solver_result.mjs';

const args = hostArguments('saved_pages_native.mjs', process.argv.includes('--save') ? ['save', 'pages', 'name'] : ['host', 'pages'],
                           ' [--only <names>] [--seconds <60>]');
const TYPES = {
  '.html': 'text/html; charset=utf-8', '.js': 'text/javascript', '.mjs': 'text/javascript', '.css': 'text/css', '.svg': 'image/svg+xml',
  '.json': 'application/json', '.png': 'image/png', '.jpg': 'image/jpeg', '.webp': 'image/webp', '.avif': 'image/avif',
  '.gif': 'image/gif', '.ico': 'image/x-icon', '.woff2': 'font/woff2', '.woff': 'font/woff',
};

if (args.save) {
  await save(args.save, join(args.pages, args.name));
  process.exit(0);
}

const seconds = Number(args.seconds ?? 60), only = args.only?.split(',');
const names = readdirSync(args.pages).filter((n) => ['index.json', 'index.html'].some((f) => existsSync(join(args.pages, n, f))));
const rows = [];
for (const name of names.filter((n) => !only || only.includes(n))) {
  const server = await serve(join(args.pages, name)), solver = solverResult();
  const session = await hostSession(args, `http://127.0.0.1:${server.address().port}/`,
                                    { solves: true, done: () => solver.document().gone.length > 0, ms: seconds * 1000, line: (n, r) => solver.take(n, r) });
  server.closeAllConnections();
  server.close();
  const of = solver.document(), some = (list) => `${list.length}${list.length ? ': ' + list.slice(0, 12).join('; ') : ''}`;
  console.log(`${name}: ${of.records.length} requests, ${of.found.length} attacks, gaps ${some(of.gaps)}, thrown ${some(of.threw)}`);
  rows.push([`${name}: its renderer lives for ${seconds} s and the host ends`, !of.gone.length && session.code === '0' && of.solving > 0,
             `status ${session.code}; ${of.gone.join('; ').slice(0, 600)}`]);
}
report(rows);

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
  const server = createServer((req, res) => {
    const it = find(req.url);
    if (!it) { res.writeHead(404, { 'Content-Length': 0 }); return res.end(); }
    let [type, bytes] = it;
    if (/html|css|svg|javascript/.test(type)) bytes = here(bytes.toString());
    res.writeHead(200, { 'Content-Type': type });
    res.end(bytes);
  });
  await new Promise((r) => server.listen(0, '127.0.0.1', r));
  return server;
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
