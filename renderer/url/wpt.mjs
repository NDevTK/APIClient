// Asks renderer/url and Chrome for Testing the same addresses: those of the web platform tests' url/resources, and says where
// the two differ, and where Chrome differs from what the tests expect.
//
//   node renderer/url/wpt.mjs <checkout of web-platform-tests> <the rows example> <chrome>
//
// The rows example is `cargo build -p renderer-url --example rows`. It ends with 1 where the two differ in a way that KEPT does
// not name.
"use strict";
import { execFileSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

const [wpt, rows, chrome] = process.argv.slice(2);
if (!chrome) throw new Error('usage: wpt.mjs <wpt> <rows> <chrome>');
const read = (name) => JSON.parse(readFileSync(join(wpt, 'url/resources', name), 'utf8')).filter((r) => typeof r === 'object');
const MEMBERS = ['href', 'origin', 'protocol', 'username', 'password', 'host', 'hostname', 'port', 'pathname', 'search', 'hash'];

// Each case: how it is asked, and what the tests expect of its members, null for a failure.
const cases = [];
const url = (from, input, base, expected) => cases.push({ from, kind: 'url', input, base: base ?? null, expected });
for (const r of [...read('urltestdata.json'), ...read('urltestdata-javascript-only.json')]) {
  url('urltestdata', r.input, r.base, r.failure ? null : r);
}
for (const r of read('toascii.json')) {
  url('toascii', `https://${r.input}/x`, null, r.output === null ? null : { host: r.output, hostname: r.output, pathname: '/x' });
}
for (const file of ['IdnaTestV2.json', 'IdnaTestV2-removed.json']) {
  for (const r of read(file)) {
    // As the tests' own runner does: an input with one of these is no host by itself.
    if (/[?#/\\:@[\]^|<>% \t\r\n]/.test(r.input) || r.input === '') continue;
    url(file, `https://${r.input}/x`, null, r.output === null ? null : { host: r.output });
  }
}
const setters = JSON.parse(readFileSync(join(wpt, 'url/resources/setters_tests.json'), 'utf8'));
for (const [member, list] of Object.entries(setters)) {
  if (member === 'comment') continue;
  for (const r of list) cases.push({ from: 'setters', kind: 'set', member, input: r.href, value: r.new_value, expected: r.expected });
}
// Every code point that is alone something: in each part of an address, special and not.
for (const scheme of ['http', 'web+x', 'file']) {
  for (let c = 0; c < 0x100; c++) {
    const s = String.fromCharCode(c);
    for (const at of [`${scheme}://u${s}s:p${s}s@h/`, `${scheme}://h${s}h/`, `${scheme}://h/p${s}p`, `${scheme}://h/?q${s}q`, `${scheme}://h/#f${s}f`, `${scheme}:p${s}p`, `${s}${scheme}://h`, `x${s}y`]) {
      url('units', at, 'http://b/c/d?e', undefined);
    }
  }
}
for (const input of ['a=b&c=d', '&&a&=&b=', 'a+b=%2B+%20', '%zz=%C3&%C3%A9=%ED%A0%80', '\u{FEFF}a=\u{1F600}', 'a=\uD800', '~!*()\'.-_=~!*()\'.-_', '%EF%BB%BFx=1']) {
  cases.push({ from: 'form', kind: 'form', input, expected: undefined });
}

// Where the parser keeps to the standard and Chrome does not.
const KEPT = [
  ['file addresses: Chrome keeps the host localhost, and whether `C|` is a drive is each system\'s own', (c) => /^\W*file:/i.test(c.input) || /^file:/.test(c.base ?? '')],
  ['schemes that Chrome alone has or takes apart', (c) => /^(android|drivefs|chromeos-steam|steam|materialized-view|isolated-app|chrome-[a-z]+):/.test(c.input)],
  ['a scheme set to one of the other sort, or with a newline in it', (c) => c.member === 'protocol'],
  ['a host whose escapes hold more than the text of a domain', (c) => /[％≮≯]|\[::%31\]|%5B|%ef%bc%85|[<>]\u00ad?\u0338/.test(c.input)],
  ['a `\\` behind the base of a scheme that is not special', (c) => c.base === 'foo://foo/a'],
  ['tabs and newlines in the fragment of a data address', (c) => /^data:.*#[^]*[\t\n\r]/.test(c.input)],
];

const hex = (s) => (s === null ? '-' : [...Array(s.length)].map((_, i) => s.charCodeAt(i).toString(16).padStart(4, '0')).join(''));
const unhex = (s) => s.replace(/..../g, (d) => String.fromCharCode(parseInt(d, 16)));
const input = cases.map((c) => (c.kind === 'url' ? ['url', hex(c.input), hex(c.base)]
  : c.kind === 'set' ? ['set', c.member, hex(c.input), hex(c.value)] : ['form', hex(c.input)]).join('\t')).join('\n') + '\n';
const ours = execFileSync(rows, { input, maxBuffer: 1 << 28 }).toString().trimEnd().split('\n')
  .map((line) => (line === 'failure' ? null : line.split('\t').map(unhex)));

const directory = mkdtempSync(join(tmpdir(), 'url-'));
const ask = (cases, members) => cases.map((c) => {
  try {
    if (c.kind === 'form') return [new URLSearchParams(c.input).toString()];
    const u = c.base == null ? new URL(c.input) : new URL(c.input, c.base);
    if (c.kind === 'set') { try { u[c.member] = c.value; } catch { /* href alone throws, and leaves it */ } }
    return members.map((m) => u[m]);
  } catch { return null; }
});
const page = `<!doctype html><meta charset=utf-8><pre id=o></pre><script>document.getElementById('o').textContent =
btoa(unescape(encodeURIComponent(JSON.stringify((${ask})(${JSON.stringify(cases.map(({ from, expected, ...c }) => c)).replace(/</g, '\\u003c').replace(/[\ud800-\udfff]/g, (s) => '\\u' + s.charCodeAt(0).toString(16))}, ${JSON.stringify(MEMBERS)}))
.replace(/[\\ud800-\\udfff]/g, (s) => '\\\\u' + s.charCodeAt(0).toString(16)))))</script>`;
writeFileSync(join(directory, 'p.html'), page);
const dom = execFileSync(chrome, ['--headless', '--no-sandbox', '--disable-gpu', `--user-data-dir=${join(directory, 'profile')}`,
  '--host-resolver-rules=MAP * 127.0.0.1', '--dump-dom', `file://${join(directory, 'p.html')}`],
{ maxBuffer: 1 << 28, stdio: ['ignore', 'pipe', 'ignore'] }).toString();
rmSync(directory, { recursive: true, force: true });
const theirs = JSON.parse(Buffer.from(/<pre id="o">([^<]*)</.exec(dom)[1], 'base64').toString('utf8'));

const show = (a) => (a === null ? 'failure' : a === undefined ? 'nothing' : JSON.stringify(a));
let differs = 0;
const kept = Object.fromEntries(KEPT.map(([name]) => [name, 0]));
const count = {};
cases.forEach((c, i) => {
  const [a, b] = [ours[i], theirs[i]];
  const row = count[c.from] ??= { cases: 0, 'differ from Chrome': 0, 'Chrome differs from the tests': 0, 'differ from the tests': 0 };
  row.cases++;
  const is = (answer) => c.expected === undefined || (c.expected === null || answer === null ? c.expected === answer
    : MEMBERS.every((m, k) => !(m in c.expected) || c.expected[m] === answer[k]));
  if (!is(b)) row['Chrome differs from the tests']++;
  if (!is(a)) row['differ from the tests']++;
  if (JSON.stringify(a) === JSON.stringify(b)) return;
  const known = KEPT.find(([, is]) => is(c));
  if (known) { kept[known[0]]++; return; }
  row['differ from Chrome']++;
  differs++;
  const parts = a && b && a.length > 1 ? MEMBERS.filter((m, k) => a[k] !== b[k]).map((m) => `${m} ${show(a[MEMBERS.indexOf(m)])}, Chrome ${show(b[MEMBERS.indexOf(m)])}`).join('; ')
    : `${show(a && a[0])}, Chrome ${show(b && b[0])}`;
  console.log(`${c.from} ${c.member ?? ''} ${show(c.input)} ${show(c.value ?? c.base)}: ${parts}${is(b) ? '' : ' (not what the tests expect)'}`);
});
console.table(count);
console.log(kept);
process.exit(differs ? 1 : 0);
