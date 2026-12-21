// Chrome's platform row on this OS and its brands, read from a capture of testing/fetch_metadata_site.mjs
// (testing/wire_capture.mjs --chrome ... --site): the navigator values its page reported and the request fields
// its navigation carried, in engine/followed_chromium.json's shapes, the row under this OS's key. It checks that
// the capture is <version>'s, that a followed build reported the file's brands and row, and that what the page read
// is what the wire said (User-Agent, Sec-CH-UA, Sec-CH-UA-Mobile, Sec-CH-UA-Platform), and exits 1 naming each
// disagreement. <version> is the followed one where it is absent; a roll names the next.
//
//   node testing/followed_platform_row.mjs <capture.jsonl> [version]
"use strict";
import { readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const followed = JSON.parse(readFileSync(join(dirname(fileURLToPath(import.meta.url)), '..', 'engine',
                                              'followed_chromium.json'), 'utf8'));
const OS = { linux: 'linux', win32: 'windows', darwin: 'macos' }[process.platform];
const ARCH = { x64: 'x86_64', arm64: 'arm64' }[process.arch];
if (!OS || !ARCH) { console.log(`no platform key for ${process.platform} ${process.arch}`); process.exit(2); }

const conns = new Map();
for (const l of readFileSync(process.argv[2], 'utf8').split('\n')) if (l) { const c = JSON.parse(l); conns.set(c.seq, c); }
const requests = [...conns.values()].sort((a, b) => a.seq - b.seq)
  .flatMap((c) => (c.h2 ? c.h2.frames.filter((f) => f.fields) : []))
  .map((f) => Object.fromEntries(f.fields));
const report = requests.find((r) => r[':path'].startsWith('/report?'));
const nav = requests.find((r) => r[':path'] === '/' && r[':authority'].startsWith('wire.test') &&
                                 r['sec-fetch-dest'] === 'document');
if (!report || !nav) {
  console.log(`the capture holds ${requests.length} requests, ${report ? '' : 'no /report, '}` +
              `${nav ? '' : 'no document navigation to wire.test/'}`);
  process.exit(1);
}
const { nav: n, high: h } = JSON.parse(decodeURIComponent(report[':path'].slice('/report?'.length)));
const quoted = (s) => JSON.stringify(s);
const brandList = (list, key) => list.map((b) => `${quoted(b.brand)};v=${quoted(b[key])}`).join(', ');

const row = {
  userAgent: n.userAgent,
  platform: n.platform,
  uaPlatform: n.uaData.platform,
  platformVersion: h.platformVersion,
  architecture: h.architecture,
  bitness: h.bitness,
  model: h.model,
  mobile: n.uaData.mobile,
  formFactors: h.formFactors,
  wow64: h.wow64,
};
const version = process.argv[3] ?? followed.fullVersion, key = `${OS}-${ARCH}`;
const full = new Map(h.fullVersionList.map((b) => [b.brand, b.version]));
const brands = n.uaData.brands.map((b) => ({ ...b, fullVersion: full.get(b.brand) ?? null }));
const disagree = [];
const same = (what, got, want) => { if (JSON.stringify(got) !== JSON.stringify(want)) disagree.push(`${what}: ${quoted(got)}, want ${quoted(want)}`); };
same('uaFullVersion', h.uaFullVersion, version);
same('fullVersionList', h.fullVersionList, brands.map((b) => ({ brand: b.brand, version: b.fullVersion })));
if (version === followed.fullVersion) {
  same('brands', brands, followed.brands);
  // The measuring machine's own OS version, which another runner image changes.
  same('row', { ...row, platformVersion: '' }, { ...followed.platforms[key], platformVersion: '' });
}
same('User-Agent field', nav['user-agent'], n.userAgent);
same('Sec-CH-UA field', nav['sec-ch-ua'], brandList(n.uaData.brands, 'version'));
same('Sec-CH-UA-Mobile field', nav['sec-ch-ua-mobile'], n.uaData.mobile ? '?1' : '?0');
same('Sec-CH-UA-Platform field', nav['sec-ch-ua-platform'], quoted(n.uaData.platform));
same('appVersion', n.appVersion, n.userAgent.slice('Mozilla/'.length));
console.log(JSON.stringify({ fullVersion: h.uaFullVersion, brands, platforms: { [key]: row } }, null, 2));
console.log(`vendor: ${quoted(n.vendor)}`);
for (const d of disagree) console.log('DISAGREES ' + d);
process.exit(disagree.length ? 1 : 0);
