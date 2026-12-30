// Performs every attack of rows.json in real Chrome and compares what fired with the row's verdict.
//
// Usage: node testing/findings/check.mjs <chrome> [<row id>...]
//   Every host name of the rows resolves to a local server, so nothing leaves the machine. A row that fires where its
//   verdict is `none`, or does not where it is `finding`, is printed as WRONG and the exit status is 1.
"use strict";
import { spawn } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const STEP_WAIT = 2500;   // after each step: the document stands, its listeners and its database writes are done
const [chrome, ...only] = process.argv.slice(2);
if (!chrome) throw new Error('usage: check.mjs <chrome> [<row id>...]');
const stated = JSON.parse(readFileSync(join(here, 'rows.json'), 'utf8'));
const rows = stated.rows.filter((r) => !only.length || only.includes(r.id));
if (only.length && rows.length !== new Set(only).size) throw new Error(`an unknown row among: ${only}`);

// The witness names its row, so a late one is never another row's. It asks the attacker's server, since the page may have no opener.
// In a path it is escaped, since its slashes would part it.
const filled = (value, id) => {
  const witness = `navigator.sendBeacon('http://attacker.test/fired-${id}')`;
  const inPath = (step) => step.open ? { ...step, open: step.open.replace(/^[^?#]*/, (path) => path.replaceAll('W', encodeURIComponent(witness))) } : step;
  return JSON.parse(JSON.stringify(value.map(inPath)).replaceAll('W', witness));
};

async function attacker(rows, wait) {
  const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
  for (const r of rows) {
    const w = open('about:blank');
    for (const s of r.steps) {
      if (s.open) {
        if (s.name !== undefined) w.name = s.name;
        w.location = s.open;
      } else (s.frame === undefined ? w : w.frames[s.frame]).postMessage(s.post, '*');
      await sleep(wait);
    }
    w.close();
  }
  await fetch('/done');
}

const steps = rows.map((r) => ({ id: r.id, steps: filled(r.steps, r.id) }));
let done;
const fired = new Promise((resolve) => { done = resolve; });
const served = new Set(), all = new Set();
/* The page that a path is of: one document stands at its name and at all below that, as a server of a single-page app has it. */
const pageOf = (path) => /^\/([a-z-]+\.html)(?:\/.*)?$/.exec(path)?.[1];
const server = createServer((req, res) => {
  const host = req.headers.host.split(':')[0], path = new URL(req.url, 'http://x').pathname;
  if (host === 'attacker.test' && path.startsWith('/fired-')) {
    all.add(path.slice('/fired-'.length));
    return res.end();
  }
  const answers = host === 'attacker.test' && rows.find((r) => r.serve && path === `/reply-${r.id}`);
  if (answers) {
    res.setHeader('access-control-allow-origin', '*');
    res.setHeader('content-type', answers.sink === 'script.src' ? 'text/javascript' : 'text/html');
    return res.end(filled(answers.serve, answers.id));
  }
  if (host === 'attacker.test' && path === '/done') {
    res.end();
    return done(all);
  }
  res.setHeader('content-type', 'text/html; charset=utf-8');
  if (host === 'attacker.test' && path === '/') {
    res.end(`<!doctype html><script>(${attacker})(${JSON.stringify(steps).replaceAll('<', '\\u003c')}, ${STEP_WAIT})</script>`);
  } else if (pageOf(path)) {
    const page = pageOf(path);
    served.add(host + page);
    for (const [name, value] of Object.entries(stated.headers[page] ?? {})) res.setHeader(name, value);
    res.end(readFileSync(join(here, 'pages', page)));
  } else { res.statusCode = 404; res.end(); }
});
await new Promise((r) => server.listen(0, '127.0.0.1', r));
const profile = mkdtempSync(join(tmpdir(), 'findings-'));
const child = spawn(chrome, ['--headless=new', '--no-sandbox', '--no-proxy-server', '--disable-popup-blocking', `--user-data-dir=${profile}`,
  `--host-resolver-rules=MAP * 127.0.0.1:${server.address().port}`, 'http://attacker.test/'], { stdio: 'ignore' });
const got = await Promise.race([fired, new Promise((r) => child.on('exit', () => r(null)))]);
child.removeAllListeners('exit');
const gone = new Promise((r) => child.on('exit', r));
child.kill();
await gone;
server.close();
rmSync(profile, { recursive: true, force: true, maxRetries: 5 });
if (!got) throw new Error('Chrome ended before the rows did');

let wrong = 0;
for (const r of rows) {
  for (const s of r.steps) {
    if (!s.open) continue;
    const u = new URL(s.open);
    if (!served.has(u.host + pageOf(u.pathname))) throw new Error(`${r.id}: ${u.host}${u.pathname} was never asked for`);
  }
  const ok = got.has(r.id) === (r.verdict === 'finding');
  wrong += !ok;
  console.log(`${ok ? 'ok   ' : 'WRONG'} ${r.id}: ${got.has(r.id) ? 'fired' : 'did not fire'}, ${r.verdict} expected`);
}
console.log(`${rows.length - wrong} of ${rows.length} rows are as stated`);
process.exit(wrong ? 1 : 0);
