// What a page's style sheets have it ask for: the sheets that they import, the faces that its texts are written in, and the images that
// its boxes show, each once, with the sheet for its referrer. The server compares each request's `Referer`, `Origin`, destination, mode and
// site with those that Chrome 159 sends for the same page, and what Chrome does not ask for is not to come.
//
//   node testing/style_requests_native.mjs --host <apiclient-host>
//   node testing/style_requests_native.mjs --chrome <chrome>     prints what Chrome sends, for `EXPECTED`
"use strict";
import { spawn } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { hostArguments, hostSession, report } from './host_session.mjs';

const args = process.argv.includes('--chrome') ? { chrome: process.argv[3] } : hostArguments('style_requests_native.mjs', ['host']);
const FONT = readFileSync(fileURLToPath(new URL('../renderer/layout/tests/Ahem.ttf', import.meta.url)));
const PIXEL = Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==', 'base64');
const face = (name, src, more = '') => `@font-face { font-family: ${name}; src: ${src}; ${more} }`;
const page = (other) => `<!doctype html><title>styles</title><link rel=stylesheet href=/a.css><link rel=stylesheet href=/policy.css>
<link rel=stylesheet href=/moved.css><style>@import "/own.css"; @import "/print.css" print; @import "/no/unsupported.css" supports(foo: bar);
${face('Own', 'url(/own.ttf)')} ${face('Unused', 'url(/no/unused.ttf)')} ${face('Hidden', 'url(/no/hidden.ttf)')} ${face('Empty', 'url(/no/empty.ttf)')}
${face('Ranged', 'url(/no/ranged.ttf)', 'unicode-range: U+61')} ${face('Second', `local("Nope"), url(${other}/first.ttf) format("truetype"), url(/second.ttf)`)}
${face('Format', 'url(/no/format.woff2) format("nope"), url(/format.ttf)')} ${face('Bold', 'url(/no/bold.ttf)', 'font-weight: 700')} ${face('Bold', 'url(/regular.ttf)')}
#own { font-family: Own; background: url(/own.png) } #own::before { content: ""; background: url(/before.png) } #none::before { background: url(/no/before.png) }
.nobody { background: url(/no/nobody.png) } #hidden { display: none; font-family: Hidden; background: url(/no/hidden.png) } #hidden b { background: url(/no/inside.png) }
#seen { visibility: hidden; background: url(/invisible.png) } #far { margin-top: 9000px; background: url(/far.png) } #zero { width: 0; height: 0; background: url(/zero.png) }
#many { background: url(/first.png), linear-gradient(red, blue), url(/second.png); border-image: url(/border.png) 1; list-style: url(/list.png); mask-image: url(/mask.png); cursor: url(/cursor.png), auto }</style>
<div id=a>a</div><div id=policy>p</div><div id=own>x</div><div id=hidden><b>x</b></div><div id=none></div><div style="font-family: Empty"></div>
<div style="font-family: Ranged">bcd</div><div style="font-family: Second">o</div><div style="font-family: Format">w</div><div style="font-family: Bold">r</div>
<div id=seen>v</div><div id=zero></div><div id=many>m</div><div id=far>f</div><div style="background: url(/attribute.png)">a</div>
<script>addEventListener('load', () => setTimeout(() => fetch('/end'), 1500))</script>`;
const files = (other) => ({
  '/': ['text/html', page(other)],
  '/a.css': ['text/css', `@import "deep/b.css"; ${face('Sheet', 'url(sheet.ttf)')} #a { font-family: Sheet; background: url(sheet.png) } @import "/no/late.css";`],
  '/deep/b.css': ['text/css', '@import "c.css"; @import "/a.css"; #a { border-image: url(deep.png) 1 }'],
  '/deep/c.css': ['text/css', ''], '/own.css': ['text/css', '#own { border-image: url(/imported.png) 1 }'], '/print.css': ['text/css', ''],
  '/policy.css': ['text/css', `@import "/policy_import.css"; @import "${other}/other.css"; #policy { background: url(/policy.png) }`, { 'Referrer-Policy': 'origin' }],
  '/policy_import.css': ['text/css', ''], '/other.css': ['text/css', '#policy { border-image: url(/other.png) 1 }'],
  '/moved.css': ['text/css', '', { Location: '/to/moved.css' }], '/to/moved.css': ['text/css', '@import "import.css";'], '/to/import.css': ['text/css', ''],
});

/** Each request as a row: its address, `Referer`, `Origin`, destination, mode and site, the two servers by `here` and `other`. */
const EXPECTED = `
here/a.css here/ - style no-cors same-origin
here/attribute.png here/ - image no-cors same-origin
here/before.png here/ - image no-cors same-origin
here/border.png here/ - image no-cors same-origin
here/cursor.png here/ - image no-cors same-origin
here/deep/b.css here/a.css - style no-cors same-origin
here/deep/c.css here/deep/b.css - style no-cors same-origin
here/deep/deep.png here/deep/b.css - image no-cors same-origin
here/far.png here/ - image no-cors same-origin
here/first.png here/ - image no-cors same-origin
here/format.ttf here/ here font cors same-origin
here/imported.png here/own.css - image no-cors same-origin
here/invisible.png here/ - image no-cors same-origin
here/list.png here/ - image no-cors same-origin
here/mask.png here/ here image cors same-origin
here/moved.css here/ - style no-cors same-origin
here/own.css here/ - style no-cors same-origin
here/own.png here/ - image no-cors same-origin
here/own.ttf here/ here font cors same-origin
here/policy.css here/ - style no-cors same-origin
here/policy.png here/ - image no-cors same-origin
here/policy_import.css here/ - style no-cors same-origin
here/print.css here/ - style no-cors same-origin
here/regular.ttf here/ here font cors same-origin
here/second.png here/ - image no-cors same-origin
here/second.ttf here/ here font cors same-origin
here/sheet.png here/a.css - image no-cors same-origin
here/sheet.ttf here/a.css here font cors same-origin
here/to/import.css here/to/moved.css - style no-cors same-origin
here/to/moved.css here/ - style no-cors same-origin
here/zero.png here/ - image no-cors same-origin
other/first.ttf here/ here font cors same-site
other/other.css here/ - style no-cors same-site
other/other.png other/other.css - image no-cors same-site
`;

const asked = [];
const serve = (name) => createServer((req, res) => {
  if (req.url === '/favicon.ico') { res.writeHead(404); res.end(); return; }
  const of = (header) => (req.headers[header] ?? '-').replaceAll(origins.here, 'here').replaceAll(origins.other, 'other');
  if (req.url !== '/' && req.url !== '/end') asked.push([name + req.url, of('referer'), of('origin'), of('sec-fetch-dest'), of('sec-fetch-mode'), of('sec-fetch-site')].join(' '));
  if (req.url === '/end') asked.ended = true;
  const known = files(origins.other)[req.url];
  const [type, text, more] = known ?? (req.url.endsWith('.png') ? ['image/png', PIXEL] : /(sheet|own|format|regular)\.ttf$/.test(req.url) ? ['font/ttf', FONT] : []);
  res.writeHead(type ? (more?.Location ? 302 : 200) : 404, { 'Content-Type': type ?? 'text/plain', 'Cache-Control': 'no-store', ...more });
  res.end(text ?? '');
});
const origins = {}, servers = {};
for (const name of ['here', 'other']) {
  servers[name] = serve(name);
  await new Promise((r) => servers[name].listen(0, '127.0.0.1', r));
  origins[name] = `http://127.0.0.1:${servers[name].address().port}`;
}
let session;
if (args.chrome) {
  const profile = mkdtempSync(join(tmpdir(), 'style-requests-'));
  const chrome = spawn(args.chrome, ['--headless', '--no-sandbox', '--disable-gpu', '--no-proxy-server', '--host-resolver-rules=MAP * 127.0.0.1',
    '--remote-debugging-port=0', `--user-data-dir=${profile}`, `${origins.here}/`], { stdio: 'ignore' });
  while (!asked.ended) await new Promise((r) => setTimeout(r, 100));
  chrome.kill();
  await new Promise((r) => chrome.on('close', r));
  rmSync(profile, { recursive: true, force: true, maxRetries: 20, retryDelay: 100 });
} else {
  session = await hostSession(args, `${origins.here}/`, { done: () => asked.ended });
}
for (const server of Object.values(servers)) { server.closeAllConnections(); server.close(); }
if (args.chrome) { console.log(asked.sort().join('\n')); process.exit(0); }

const expected = EXPECTED.trim().split('\n'), came = [...asked];
const missing = expected.filter((row) => !came.includes(row)), more = came.filter((row) => !expected.includes(row));
const twice = came.filter((row, at) => came.indexOf(row) !== at);
report([
  ['each request that the sheets lead to is the one that Chrome sends', missing.length === 0, missing.join('; ') || `${expected.length}`],
  ['nothing else is asked for', more.length === 0, more.join('; ') || 'nothing'],
  ['nothing is asked for twice', twice.length === 0, twice.join('; ') || 'nothing'],
], session);
