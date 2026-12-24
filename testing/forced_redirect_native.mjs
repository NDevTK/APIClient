// A forced path's load that redirects, counted at the server: apiclient-host --seed opens a loopback page that loads
// `/plain/a` in a frame, and, only where its fragment is `#go`, loads `/forced/a` in another and fetches `/data/a`, each
// two seconds after it asks. Every `/x/a` redirects to `/x/b` and that to `/x/end`. With the page's origin granted, each
// forced address reaches the server once, in the chain's order, and the first no sooner than the page's timer. The grant
// leaves out the tool's own drives: one calls the timer's function itself, at no moment of the page's clock. The controls:
// the plain chain, which the page's own act makes, and the same page with nothing granted, whose forced addresses never
// reach the server.
//
//   node testing/forced_redirect_native.mjs --host <apiclient-host> --engine <qjs.cwasm>
"use strict";
import { mkdirSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { join } from 'node:path';
import { hostArguments, hostSession, report } from './host_session.mjs';

const args = hostArguments('forced_redirect_native.mjs', ['host']);

const DELAY = 2000;
const PAGE = '<!doctype html><html><head><title>redirect</title></head><body><iframe src="/plain/a"></iframe><script>' +
  'if (location.hash === "#go") setTimeout(function () {' +
  '  var f = document.createElement("iframe"); f.src = "/forced/a"; document.body.appendChild(f); fetch("/data/a");' +
  '}, ' + DELAY + ');' +
  '</script></body></html>';

/* Every value a grant can name (host/zone's SIGNALS) but the actor `drive`: the person widened the origin to every request
   of a forced path. */
const GRANTS = {
  destination: 'program subresource value', actor: 'page tool', provenance: 'observed derived forced',
  'doc-reach': 'observed derived forced', cookies: 'yes no', 'header-authority': 'none unknown',
  witness: 'pinned unpinned unstated', bytes: 'concrete example unstated', 'url-authority': 'present unknown', lineage: 'unknown',
  reaches: 'attacker-site another-party', method: 'GET',
};

/** The page's requests, until each of `chains` ended and then `after` milliseconds more. */
async function run(granted, chains, after) {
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
  const started = Date.now();
  const session = await hostSession(args, origin + '/', {
    done: () => chains.every((name) => hits.some(([p]) => p === `/${name}/end`)), after, ms: 180000,
    prepare(profile) {
      if (!granted) return;
      mkdirSync(join(profile, 'Default'));
      writeFileSync(join(profile, 'Default', 'Egress Grants'), 'apiclient-egress-grants/1\n' +
        Object.entries(GRANTS).map(([name, values]) => `${origin}\t${name}\t${values}\n`).join(''));
    } });
  const took = Date.now() - started;
  server.close();
  return { hits, took, code: session.code };
}

const chain = (hits, name) => hits.filter(([p]) => p.startsWith(`/${name}/`));
const once = (hits, name) => chain(hits, name).map(([p]) => p).join() === `/${name}/a,/${name}/b,/${name}/end`;
// What is not sent has as long to be as what was.
const granted = await run(true, ['plain', 'forced', 'data'], 3000), plain = await run(false, ['plain'], granted.took);
const rows = [];
for (const [what, r] of [['granted', granted], ['default', plain]]) {
  rows.push([`${what}: the page's own chain is sent once`, once(r.hits, 'plain'), chain(r.hits, 'plain')]);
  rows.push([`${what}: the host ran to its end`, r.code === '0', r.code]);
}
for (const name of ['forced', 'data']) {
  const c = chain(granted.hits, name);
  rows.push([`granted: the ${name} chain is sent once, in order`, once(granted.hits, name), c]);
  rows.push([`granted: the ${name} chain waits for the page's timer`, c.length > 0 && c.every(([, ms]) => ms >= DELAY), c]);
  rows.push([`default: the ${name} chain is not sent`, chain(plain.hits, name).length === 0, chain(plain.hits, name)]);
}
report(rows.map(([what, ok, detail]) => [what, ok, JSON.stringify(detail)]));
