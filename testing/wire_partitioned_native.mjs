// Which cookies a server is sent and a script of its document reads, by the pages around: a cookie that is `Partitioned` is kept by the site of the page
// and by whether a document of another site stands between, and one of a page whose origin is null comes to no other page. What this browser does is
// compared with what Chrome 159.0.8154.112 did for the same pages, and with `--chrome` with what one does now.
//
//   node testing/wire_partitioned_native.mjs --host <apiclient-host> [--chrome <Chrome's binary>] [--log <file>]
"use strict";
import { spawn } from 'node:child_process';
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { hostArguments, hostSession, report } from './host_session.mjs';

const args = hostArguments('wire_partitioned_native.mjs', ['host'], ' [--chrome <binary>] [--log <file>]');
// A page by its host and what it does: `set` cookies by its reply or by a `script`, have a `frame`, be in a sandbox (`alone`), or `ask` for another with
// credentials. Its name stands in what is compared.
const at = (host, name, does = {}) => `http://${host}.localhost:PORT/${name}?${encodeURIComponent(JSON.stringify(does))}`;
const cookie = (of) => `${of}; Secure; SameSite=None`, parted = (of) => `${cookie(of)}; Partitioned`;
const b = (name, does) => at('b', name, does);
const PAGES = [
  at('a', '1', { frame: b('sets', { set: [parted('p=1'), cookie('u=1'), cookie('p=plain')], ask: b('asked') }) }),
  at('a', '2', { frame: b('again') }),
  at('c', '3', { frame: b('elsewhere') }),
  b('alone', { set: [parted('t=top')] }),
  b('5', { frame: b('within its own') }),
  b('6', { frame: at('a', '6a', { frame: b('behind another', { set: [parted('anc=1')] }) }) }),
  b('alone again', { frame: at('a', '7a', { frame: b('behind another again') }) }),
  at('c', '8', { alone: true, frame: b('in a sandbox', { set: [parted('sb=1')] }) }),
  at('c', '9', { alone: true, frame: b('in a sandbox again') }),
  at('d', '10', { alone: true, frame: b('in another sandbox') }),
  at('d', '11', { ask: b('asked elsewhere', { set: [parted('viad=1')] }) }),
  at('d', '12', { frame: b('by a script', { script: parted('js=1') }) }),
  at('d', '13', { frame: b('changes', { set: [`${cookie('p=')}; Max-Age=0`, parted('js=2')] }) }),
  at('d', '14', { frame: b('changed') }),
  b('at last'),
];
const WANTED = `sets has -, reads p=1; u=1; p=plain
asked has p=1; u=1; p=plain
again has p=1; u=1; p=plain, reads p=1; u=1; p=plain
elsewhere has u=1; p=plain, reads u=1; p=plain
alone has u=1; p=plain, reads u=1; p=plain; t=top
5 has u=1; p=plain; t=top, reads u=1; p=plain; t=top
within its own has u=1; p=plain; t=top, reads u=1; p=plain; t=top
6 has u=1; p=plain; t=top, reads u=1; p=plain; t=top
behind another has u=1; p=plain, reads u=1; p=plain; anc=1
alone again has u=1; p=plain; t=top, reads u=1; p=plain; t=top
behind another again has u=1; p=plain; anc=1, reads u=1; p=plain; anc=1
in a sandbox has u=1; p=plain
in a sandbox again has u=1; p=plain
in another sandbox has u=1; p=plain
asked elsewhere has u=1; p=plain
by a script has u=1; p=plain; viad=1, reads u=1; p=plain; viad=1; js=1
changes has u=1; p=plain; viad=1; js=1, reads u=1; viad=1; js=2
changed has u=1; viad=1; js=2, reads u=1; viad=1; js=2
at last has u=1; t=top, reads u=1; t=top`.split('\n');

/* What the pages of `b` had, by name, as one of the two goes from page to page. */
async function told(run) {
  const has = new Map(), reads = new Map();
  let port, isOver = false;
  const server = createServer((req, res) => {
    const url = new URL(req.url, 'http://x'), name = decodeURIComponent(url.pathname.slice(1)), host = req.headers.host.split('.')[0];
    if (name === 'favicon.ico') return res.end();
    if (name === 'reads') { const [of, what] = JSON.parse(decodeURIComponent(url.search.slice(1))); reads.set(of, what); isOver ||= of === 'at last'; return res.end(); }
    const does = JSON.parse(decodeURIComponent(url.search.slice(1))), at = PAGES.findIndex((page) => new URL(page.replace('PORT', port)).pathname === url.pathname), next = PAGES[at + 1];
    if (host === 'b') has.set(name, req.headers.cookie ?? '-');
    res.setHeader('Content-Type', 'text/html');
    if (does.set) res.setHeader('Set-Cookie', does.set);
    if (does.alone) res.setHeader('Content-Security-Policy', 'sandbox allow-scripts');
    const text = (of) => JSON.stringify(of.replaceAll('PORT', port)).replaceAll('<', '\\u003c');
    res.end(`<!doctype html><body><script>${does.script ? `document.cookie = ${text(does.script)};` : ''}
      try { const what = document.cookie; if (${host === 'b'}) fetch('/reads?' + encodeURIComponent(JSON.stringify([${text(name)}, what])), { credentials: 'omit' }); } catch { /* It has none in a sandbox. */ }
      ${does.frame ? `document.body.append(Object.assign(document.createElement('iframe'), { src: ${text(does.frame)} }));` : ''}
      ${does.ask ? `fetch(${text(does.ask)}, { credentials: 'include', mode: 'no-cors' });` : ''}
      ${at >= 0 && next ? `setTimeout(() => { location = ${text(next)}; }, 1200);` : ''}</script>`);
  });
  await new Promise((r) => server.listen(0, '127.0.0.1', r));
  port = server.address().port;
  const last = await run(PAGES[0].replace('PORT', port), () => isOver);
  server.close();
  server.closeAllConnections();
  return [[...has].map(([name, of]) => `${name} has ${of}${reads.has(name) ? `, reads ${reads.get(name)}` : ''}`), last];
}

const rows = [];
const compare = (who, all) => {
  for (const line of WANTED) {
    const name = line.split(' has ')[0], own = all.find((of) => of.startsWith(`${name} has `));
    rows.push([`${who}: ${name}`, own === line, own ?? 'nothing']);
  }
};
const [ours, last] = await told((address, done) => hostSession(args, address, { done, ms: 90000, extra: ['--disable-solver'] }));
compare('this browser', ours);
if (args.chrome) {
  const dir = mkdtempSync(join(tmpdir(), 'partitioned-'));
  const [chrome] = await told(async (address, done) => {
    const browser = spawn(args.chrome, ['--headless', '--no-sandbox', `--user-data-dir=${dir}`, '--host-resolver-rules=MAP * 127.0.0.1', address], { stdio: 'ignore' });
    for (const end = Date.now() + 60000; !done() && Date.now() < end;) await new Promise((r) => setTimeout(r, 100));
    browser.kill();
    await new Promise((r) => browser.on('exit', r));
  });
  // Chrome's other processes write to it a moment longer than the one that was ended.
  rmSync(dir, { recursive: true, force: true, maxRetries: 10, retryDelay: 500 });
  compare('Chrome', chrome);
}
if (args.log) writeFileSync(args.log, last.text);
report(rows, last);
