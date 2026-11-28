// A site for testing/wire_capture.mjs --site: rows of RFC 6265bis-22 cookie behaviour, read from what Chrome puts
// on the wire. Row N runs on its own registrable domain (www.rN.test) so no row's cookies reach another's:
//   1. a top-level navigation to /set, whose reply carries the row's Set-Cookie fields;
//   2. that document's document.cookie writes, then a same-origin fetch of /read (its Cookie field is the HTTP
//      retrieval) and of /dc (whose query is document.cookie, the non-HTTP retrieval);
//   3. a top-level navigation to other.test, whose page fetches www.rN.test/xread with credentials (its reply
//      carries the row's cross-site Set-Cookie fields) and loads www.rN.test/ximg;
//   4. a top-level navigation from there back to www.rN.test/xnav (cross-site, GET), whose page reports
//      document.cookie at /dc2 and moves on to row N+1.
// Run as a CLI over a capture, it prints each row's Cookie fields and document.cookie values.
//
//   node testing/wire_capture.mjs --chrome <chrome> <out.jsonl> <port> --site testing/cookie_jar_site.mjs
//   node testing/cookie_jar_site.mjs <out.jsonl>
"use strict";
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

const long = (n) => 'x'.repeat(n);
/* Each row: `set`, the Set-Cookie fields of /set; `dc`, the document's document.cookie writes; `xset`, the
   Set-Cookie fields of the cross-site /xread. `{host}` stands for the row's registrable domain. */
export const ROWS = [
  { what: 'basic', set: ['a=1'], dc: ['b=2'] },
  { what: 'paths', set: ['p=1; Path=/set', 'q=1; Path=/', 'r=1; Path=/rea', 's=1; Path=/read/'] },
  { what: 'domain attribute', set: ['d=1; Domain={host}', 'e=1; Domain=.{host}', 'f=1; Domain=other.test',
                                    'g=1; Domain=test', 'du=1; Domain=WWW.{HOST}'] },
  { what: 'httponly', set: ['h=1; HttpOnly', 'h2=1'], dc: ['h=2', 'h3=1; HttpOnly'] },
  { what: '__Secure- prefix', set: ['__Secure-a=1', '__Secure-b=1; Secure', '__secure-c=1; Secure'] },
  { what: '__Host- prefix', set: ['__Host-a=1; Secure; Path=/', '__Host-b=1; Secure', '__HOST-d=1; Secure; Path=/',
                                  '__Host-c=1; Secure; Path=/; Domain=www.{host}'] },
  { what: 'empty name', set: ['=v1', 'v2', '=__Host-x', '__Secure-y'] },
  { what: 'expiry', set: ['x=1; Max-Age=0', 'y=1; Expires=Thu, 01 Jan 1970 00:00:00 GMT', 'z=1; Max-Age=3600',
                          'w=1; Expires=Fri, 01 Jan 2100 00:00:00 GMT'] },
  { what: 'delete from document.cookie', set: ['k=1', 'k2=1'], dc: ['k=; Max-Age=0', 'k2=; expires=Thu, 01 Jan 1970 00:00:00 GMT'] },
  { what: 'samesite', set: ['s1=1; SameSite=Strict', 's2=1; SameSite=Lax', 's3=1; SameSite=None; Secure',
                            's4=1; SameSite=None', 's5=1', 's6=1; SameSite=bogus'] },
  { what: 'cross-site set', xset: ['t1=1; SameSite=None; Secure', 't2=1; SameSite=Lax', 't3=1'] },
  { what: 'whitespace', set: ['  sp  =  v w  ; Path = / ', 'tab\t=\tv\t'] },
  { what: 'control characters', dc: ['c1=a\u0001b', 'c2=ok', 'c3=a\u007fb'] },
  { what: 'quotes and equals', set: ['qq="a b"', 'eq=a=b=c'] },
  { what: 'same name, two paths', set: ['m=root; Path=/', 'm=deep; Path=/read'] },
  { what: 'dates', set: ['da=1; Expires=Wed, 21 Oct 2099 07:28:00 GMT', 'db=1; expires=21-Oct-99 07:28:00',
                         'dd=1; Expires=garbage', 'de=1; Expires=Jan 1 2099 00:00:00', 'df=1; Expires=31 Feb 2099 00:00:00'] },
  { what: 'max-age forms', set: ['ma=1; Max-Age=-1', 'mb=1; Max-Age=abc', 'mc=1; Max-Age=1x', 'md=1; Max-Age=',
                                 'me=1; Max-Age=0; Expires=Fri, 01 Jan 2100 00:00:00 GMT'] },
  { what: 'size limits', set: ['L=' + long(4095), 'M=' + long(4096)] },
  { what: 'long attribute', set: ['pa=1; Path=/' + long(1100), 'pb=1; Domain=' + long(1100) + '.{host}'] },
  { what: 'document.cookie attributes', dc: ['dd=1; path=/', 'de=1; domain={host}', 'df=1; Secure', 'dg=1; path=/nope'] },
  { what: 'replacement with a new value', set: ['o1=1', 'o2=1'], dc: ['o1=2'] },
  { what: 'replacement with the same value', set: ['o3=1', 'o4=1'], dc: ['o3=1'] },
  { what: 'replacement within one reply', set: ['o5=1', 'o6=1', 'o5=2', 'o7=1', 'o8=1', 'o7=1'] },
  { what: 'replacement, same value, new attributes', set: ['o9=1', 'oa=1'], dc: ['o9=1; Max-Age=3600'] },
  { what: 'non-ASCII value', dc: ['u=é'] },
  { what: 'empty value and empty pair', set: ['ev=', '='], dc: [''] },
];

export const hosts = ['www.r1.test', '*.test'];
export const start = '/set?1';
export const wait = 4000 + 1200 * ROWS.length;

const html = (body) => ({ status: 200, headers: [['content-type', 'text/html; charset=utf-8']], body:
  `<!doctype html><meta charset=utf-8><body><script>${body}</script>` });
const fill = (s, n) => s.replaceAll('{host}', `r${n}.test`).replaceAll('{HOST}', `R${n}.TEST`);

export function reply({ authority, path }) {
  const port = authority.split(':')[1];
  const u = new URL('https://' + authority + path);
  const n = Number(u.search.slice(1).split('&')[0]);
  const row = ROWS[n - 1];
  const at = (h, p) => `https://${h}:${port}${p}`;
  const R = (p) => `fetch(${JSON.stringify(p)}, { credentials: 'include' }).catch(() => {})`;
  if (u.pathname === '/set') {
    if (!row) return html('');
    return { ...html(`(async () => {
${(row.dc || []).map((w) => `document.cookie = ${JSON.stringify(fill(w, n))};`).join('\n')}
await ${R('/read?' + n)};
await fetch('/dc?${n}&v=' + encodeURIComponent(document.cookie)).catch(() => {});
location.href = ${JSON.stringify(at('www.other.test', '/x?' + n))};
})();`), headers: [['content-type', 'text/html; charset=utf-8'], ...(row.set || []).map((v) => ['set-cookie', fill(v, n)])] };
  }
  if (u.pathname === '/x') return html(`(async () => {
await fetch(${JSON.stringify(at(`www.r${n}.test`, '/xread?' + n))}, { credentials: 'include', mode: 'no-cors' }).catch(() => {});
await new Promise((r) => { const i = new Image(); i.onload = i.onerror = r; i.src = ${JSON.stringify(at(`www.r${n}.test`, '/ximg?' + n))}; });
location.href = ${JSON.stringify(at(`www.r${n}.test`, '/xnav?' + n))};
})();`);
  if (u.pathname === '/xread') return { status: 200, headers: (row.xset || []).map((v) => ['set-cookie', fill(v, n)]), body: 'ok' };
  if (u.pathname === '/xnav') return html(`(async () => {
await fetch('/dc2?${n}&v=' + encodeURIComponent(document.cookie)).catch(() => {});
location.href = ${JSON.stringify(at(`www.r${n + 1}.test`, '/set?' + (n + 1)))};
})();`);
  return { status: 200, headers: [], body: 'ok' };
}

/* Each row's observations from a capture: the Cookie field of /read, /xread, /ximg and /xnav (null where Chrome
   sent none), and document.cookie as /dc and /dc2 reported it. */
export function observations(file) {
  const out = ROWS.map(() => ({}));
  for (const l of readFileSync(file, 'utf8').split('\n')) {
    if (!l) continue;
    for (const f of (JSON.parse(l).h2 || { frames: [] }).frames) {
      if (!f.fields) continue;
      const get = (n) => f.fields.filter(([k]) => k === n).map(([, v]) => v);
      const u = new URL('https://x' + get(':path')[0]);
      const n = Number(u.search.slice(1).split('&')[0]), name = u.pathname.slice(1);
      if (!out[n - 1]) continue;
      if (name === 'dc' || name === 'dc2') out[n - 1][name] = u.searchParams.get('v');
      else if (['read', 'xread', 'ximg', 'xnav'].includes(name)) {
        const c = get('cookie');
        out[n - 1][name] = c.length ? c.join('; ') : null;
      }
    }
  }
  return out;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const obs = observations(process.argv[2]);
  ROWS.forEach((r, i) => console.log(JSON.stringify({ row: i + 1, what: r.what, ...obs[i] })));
}
