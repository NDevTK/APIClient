// A site for testing/wire_capture.mjs --site: one page whose load makes the request kinds Fetch Metadata Request
// Headers distinguish (navigations, subresources by destination, fetch by mode, same-origin, same-site and
// cross-site targets, redirect chains that leave and re-enter the origin, a preflight) and reports the page's
// navigator values in a request path. Run as a CLI over a capture, it prints each request's metadata.
//
//   node testing/wire_capture.mjs --chrome <chrome> <out.jsonl> <port> --site testing/fetch_metadata_site.mjs
//   node testing/fetch_metadata_site.mjs <out.jsonl>
"use strict";
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

export const hosts = ['wire.test', 'sub.wire.test', 'other.test'];
export const start = '/';
export const wait = 12000;

const CORS = [['access-control-allow-origin', '*'], ['access-control-allow-headers', '*'],
              ['access-control-allow-methods', 'GET, POST, PUT']];
const TYPES = { js: 'text/javascript', css: 'text/css', png: 'image/png', html: 'text/html; charset=utf-8' };

function page(port) {
  const at = (h, p) => `https://${h}:${port}${p}`;
  const chain = (end, ...hops) =>
    hops.slice(0, -1).reduceRight((to, h) => at(h, '/redir?to=' + encodeURIComponent(to)), at(hops.at(-1), end));
  return `<!doctype html><meta charset=utf-8><title>fetch metadata</title>
<link rel=stylesheet href="/s.css">
<link rel=preload as=font href="${at('other.test', '/f.woff2')}" crossorigin>
<script src="/a.js"></script>
<script src="${at('other.test', '/x.js')}"></script>
<script src="${at('sub.wire.test', '/c.js')}" crossorigin></script>
<img src="/i.png"><img src="${at('other.test', '/i.png')}">
<iframe src="${at('other.test', '/frame.html')}"></iframe>
<iframe src="${at('sub.wire.test', '/frame.html')}"></iframe>
<script>
const R = (p, o) => fetch(p, o).catch(() => {});
R('/f-same');
R('${at('sub.wire.test', '/f-samesite')}');
R('${at('other.test', '/f-cross')}');
R('${at('other.test', '/f-nocors')}', { mode: 'no-cors' });
R('/f-sameorigin-mode', { mode: 'same-origin' });
R('/f-post', { method: 'POST', body: 'x' });
R('${at('other.test', '/f-preflight')}', { method: 'PUT', headers: { 'x-a': '1' } });
R('${chain('/r-cors', 'wire.test', 'other.test', 'wire.test')}');
R('${chain('/r-nocors', 'wire.test', 'other.test', 'wire.test')}', { mode: 'no-cors' });
R('${chain('/r-post-samesite', 'wire.test', 'sub.wire.test', 'wire.test')}', { method: 'POST', body: 'y' });
R('${chain('/r-post-cross', 'wire.test', 'other.test', 'wire.test')}', { method: 'POST', body: 'z' });
navigator.sendBeacon('/beacon', 'b');
new Worker('/w.js');
const nav = { userAgent: navigator.userAgent, appVersion: navigator.appVersion, platform: navigator.platform,
              vendor: navigator.vendor, uaData: navigator.userAgentData && navigator.userAgentData.toJSON() };
(navigator.userAgentData ? navigator.userAgentData.getHighEntropyValues(['architecture', 'bitness', 'formFactors',
  'fullVersionList', 'model', 'platformVersion', 'uaFullVersion', 'wow64']) : Promise.resolve(null))
  .then((h) => R('/report?' + encodeURIComponent(JSON.stringify({ nav, high: h }))))
  .then(() => setTimeout(() => { location.href = '/nav-script'; }, 3000));
</script>`;
}

export function reply({ method, authority, path }) {
  const port = authority.split(':')[1];
  const u = new URL('https://' + authority + path);
  if (method === 'OPTIONS') return { status: 204, headers: CORS, body: '' };
  if (u.pathname === '/redir') return { status: 302, headers: [['location', u.searchParams.get('to')], ...CORS], body: '' };
  const ext = /\.([a-z0-9]+)$/.exec(u.pathname);
  const type = ext ? TYPES[ext[1]] || 'application/octet-stream' : 'text/plain';
  if (u.pathname === '/' && authority.startsWith('wire.test'))
    return { status: 200, headers: [['content-type', TYPES.html]], body: page(port) };
  if (u.pathname === '/frame.html')
    return { status: 200, headers: [['content-type', TYPES.html]], body: '<!doctype html><img src="/in-frame.png">' };
  return { status: 200, headers: [['content-type', type], ...CORS], body: u.pathname.endsWith('.js') ? '' : 'ok' };
}

// The CLI: every request of a capture in arrival order, as `<host><path>` and its metadata fields.
const SHOWN = ['sec-fetch-site', 'sec-fetch-mode', 'sec-fetch-dest', 'sec-fetch-user', 'sec-fetch-storage-access',
               'origin', 'referer', 'user-agent', 'sec-ch-ua', 'sec-ch-ua-mobile', 'sec-ch-ua-platform'];
if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const conns = new Map();
  for (const l of readFileSync(process.argv[2], 'utf8').split('\n')) if (l) { const c = JSON.parse(l); conns.set(c.seq, c); }
  for (const c of [...conns.values()].sort((a, b) => a.seq - b.seq)) {
    for (const f of (c.h2 ? c.h2.frames.filter((x) => x.fields) : [])) {
      const m = Object.fromEntries(f.fields.map(([n, v]) => [n, v]));
      console.log(`${m[':method']} ${m[':authority']}${m[':path'].slice(0, 120)}`);
      for (const n of SHOWN) if (n in m) console.log(`    ${n}: ${m[n]}`);
      for (const [n] of f.fields) if (n.startsWith('sec-') && !SHOWN.includes(n)) console.log(`    ${n}: ${m[n]}`);
    }
    for (const head of c.h1 || []) console.log('HTTP/1.1 ' + head.join('\n    '));
  }
}
