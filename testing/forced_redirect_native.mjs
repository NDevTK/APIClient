// A forced path's load that redirects, counted at the server: apiclient-host --seed opens a loopback page that loads
// `/plain/a` in a frame, and, only where its fragment is `#go`, loads `/forced/a` in another and fetches `/data/a`, each
// two seconds after it asks. Every `/x/a` redirects to `/x/b` and that to `/x/end`. With the page's origin granted, each
// forced address reaches the server once, in the chain's order, and the first no sooner than the page's timer. The
// controls: the plain chain, which the page's own act makes, and the same page with nothing granted, whose forced
// addresses never reach the server.
//
//   node testing/forced_redirect_native.mjs --host <apiclient-host> --engine <qjs.wasm> --store <object store>
//                                           [--log <prefix>]
"use strict";
import { spawn } from 'node:child_process';
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';

const args = {};
for (let i = 2; i < process.argv.length; i += 2) args[process.argv[i].replace(/^--/, '')] = process.argv[i + 1];
if (!args.host || !args.engine || !args.store) {
  console.log('usage: node testing/forced_redirect_native.mjs --host <apiclient-host> --engine <qjs.wasm> ' +
              '--store <object store> [--log <prefix>]');
  process.exit(2);
}

const DELAY = 2000;
const PAGE = '<!doctype html><html><head><title>redirect</title></head><body><iframe src="/plain/a"></iframe><script>' +
  'if (location.hash === "#go") setTimeout(function () {' +
  '  var f = document.createElement("iframe"); f.src = "/forced/a"; document.body.appendChild(f); fetch("/data/a");' +
  '}, ' + DELAY + ');' +
  '</script></body></html>';

/* Every value a grant can name (host/zone's SIGNALS): the person widened the origin to all of the tool's requests. */
const GRANTS = {
  destination: 'program subresource value', actor: 'page tool drive', provenance: 'observed derived forced',
  'doc-reach': 'observed derived forced', cookies: 'yes no', 'header-authority': 'none unknown',
  witness: 'pinned unpinned unstated', bytes: 'concrete example unstated', 'url-authority': 'present unknown', lineage: 'unknown',
  reaches: 'attacker-site another-party', method: 'GET',
};

async function run(granted) {
  const hits = [];
  let opened = 0;
  const server = createServer((req, res) => {
    const path = new URL(req.url, 'http://x').pathname;
    if (path === '/') opened ||= Date.now();
    hits.push([path, Date.now() - opened]);
    const hop = /^\/(plain|forced|data)\/([ab])$/.exec(path);
    if (hop) res.writeHead(302, { Location: `/${hop[1]}/${hop[2] === 'a' ? 'b' : 'end'}`, 'Cache-Control': 'no-store' });
    else res.writeHead(200, { 'Content-Type': 'text/html; charset=utf-8', 'Cache-Control': 'no-store' });
    res.end(path === '/' ? PAGE : hop ? '' : '<p>end');
  });
  await new Promise((r) => server.listen(0, '127.0.0.1', r));
  const origin = `http://127.0.0.1:${server.address().port}`;
  const userData = mkdtempSync(join(tmpdir(), 'forced-redirect-host-'));
  if (granted) {
    mkdirSync(join(userData, 'Default'));
    writeFileSync(join(userData, 'Default', 'Egress Grants'), 'apiclient-egress-grants/1\n' +
      Object.entries(GRANTS).map(([name, values]) => `${origin}\t${name}\t${values}\n`).join(''));
  }
  const host = spawn(args.host, ['--engine', args.engine, '--net-process', join(dirname(args.host), 'apiclient-net-process'),
                                 '--store', args.store, '--user-data-dir', userData, '--seed', origin + '/'],
                     { stdio: ['ignore', 'pipe', 'pipe'],
                       env: { ...process.env, NO_PROXY: '127.0.0.1', no_proxy: '127.0.0.1' } });
  let out = '';
  host.stdout.on('data', (d) => { out += d; });
  host.stderr.on('data', (d) => { out += d; });
  const code = await new Promise((r) => host.on('close', (c, sig) => r(sig || c)));
  server.close();
  rmSync(userData, { recursive: true, force: true });
  if (args.log) writeFileSync(`${args.log}-${granted ? 'granted' : 'default'}.log`, out);
  return { hits, code };
}

const chain = (hits, name) => hits.filter(([p]) => p.startsWith(`/${name}/`));
const once = (hits, name) => chain(hits, name).map(([p]) => p).join() === `/${name}/a,/${name}/b,/${name}/end`;
const granted = await run(true), plain = await run(false);
const rows = [];
for (const [what, r] of [['granted', granted], ['default', plain]]) {
  rows.push([`${what}: the page's own chain is sent once`, once(r.hits, 'plain'), chain(r.hits, 'plain')]);
  rows.push([`${what}: the host ended by itself`, r.code === 0, r.code]);
}
for (const name of ['forced', 'data']) {
  const c = chain(granted.hits, name);
  rows.push([`granted: the ${name} chain is sent once, in order`, once(granted.hits, name), c]);
  rows.push([`granted: the ${name} chain waits for the page's timer`, c.length > 0 && c.every(([, ms]) => ms >= DELAY), c]);
  rows.push([`default: the ${name} chain is not sent`, chain(plain.hits, name).length === 0, chain(plain.hits, name)]);
}
for (const [what, ok, detail] of rows) console.log(`  ${ok ? 'PASS' : 'FAIL'} ${what} (${JSON.stringify(detail)})`);
process.exit(rows.every((r) => r[1]) ? 0 : 1);
