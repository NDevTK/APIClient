// The host over the pages of rows.json: each page is opened as a person opens it, without an attack, and what the solver then says it
// proved is compared with the rows of the page that take no other page. Every finding has to be a row's, and a row that is no finding
// must not be one. With `--chrome`, each attack that was found is opened in real Chrome, where its alert has to show.
//
//   node testing/findings/host.mjs --host <apiclient-host> [--chrome <binary>]
"use strict";
import { spawn } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { hostArguments, hostSession, report } from '../host_session.mjs';
import { solverResult } from '../solver_result.mjs';

const here = dirname(fileURLToPath(import.meta.url));
const args = hostArguments('findings/host.mjs', ['host'], ' [--chrome <binary>]');
const stated = JSON.parse(readFileSync(join(here, 'rows.json'), 'utf8')), rows = stated.rows;
// A page stands at its name and at all below that, as a server of a single-page app has it.
const pageOf = (path) => path.replace(/(\.html)\/.*/, '$1');
const server = createServer((q, r) => {
  const path = pageOf(new URL(q.url, 'http://x').pathname);
  let body = null;
  try { body = readFileSync(join(here, 'pages', path)); } catch { /* no page of that name */ }
  r.writeHead(body ? 200 : 404, { 'Content-Type': 'text/html; charset=utf-8', 'Cache-Control': 'no-store', ...stated.headers[path.slice(1)] });
  r.end(body ?? '');
});
await new Promise((r) => server.listen(0, '127.0.0.1', r));
const origin = `http://127.0.0.1:${server.address().port}`;

// A row's page as the person opens it: with a query and a fragment that attack nothing, or the row's own query.
const visits = new Map();
for (const row of rows) {
  const last = row.steps.findLast((s) => s.open), { pathname, search, hash } = new URL(last.open);
  const own = pageOf(pathname), page = `${own}${!search || search.includes('W') ? '?q=1' : search}#a`;
  // A message to the page itself is a step more on the same page.
  const post = row.steps.length === 2 && row.steps[1].post !== undefined && row.steps[1].frame === undefined;
  const from = [last.name && 'window.name', hash.includes('W') && 'location.hash', search.includes('W') && 'location.search', pathname !== own && 'location.pathname', post && 'message 1', row.opener && 'window.opener'];
  if (!visits.has(page)) visits.set(page, []);
  visits.get(page).push({ ...row, attack: row.steps.length === 1 || post ? last : null, from: from.filter(Boolean).sort().join(' and ') });
}

const plain = (text) => { try { return decodeURIComponent(text); } catch { return text; } };
// What an attack sets, however the address spells it.
const sets = (open, name) => {
  const { pathname, search, hash } = new URL(open);
  return JSON.stringify([...[pathname, search, hash].map(plain), name ?? '']);
};
const verdicts = [], found = [];
for (const [page, of] of visits) {
  const solver = solverResult();
  let done = false;
  const session = await hostSession(args, origin + page, { solves: true, done: () => done, ms: 60000, line: (name, body) => {
    solver.take(name, body);
    done ||= name === '@SOLVED' || name === '@SOLVERGONE' || name === '@SOLVING' && !body.solved;
  } });
  const said = solver.document(), program = (text) => text?.replaceAll(/alert\(\d+\)/g, 'W');
  // Which text runs is the solver's to choose; that one from these sources does at this sink is the row's to say.
  const is = (row, f) => row.attack && row.sink === f.sink && row.from === f.source.split(' and ').sort().join(' and ');
  for (const row of of) {
    const hit = said.found.find((f) => row.verdict === 'finding' ? is(row, f)
      // Which message a finding takes no address says: one by a message has to be a row's that is a finding.
      : row.attack && row.steps.length === 1 && sets(row.attack.open, row.attack.name) === sets(program(f.attack[0].address), program(f.attack[0].name)));
    if (row.verdict === 'finding' && hit) found.push({ id: row.id, finding: hit });
    verdicts.push({ ...row, hit: !!hit, why: [...said.gaps, ...said.threw, ...said.gone].join('; ') });
  }
  const more = said.found.filter((f) => !of.some((row) => row.verdict === 'finding' && is(row, f)));
  for (const f of more) verdicts.push({ id: page, verdict: 'none', hit: true, why: `${f.sink} by ${JSON.stringify(f.attack)}` });
  if (session.code !== '0') verdicts.push({ id: page, verdict: 'none', hit: true, why: `the host ended with ${session.code}` });
}

for (const v of verdicts.filter((v) => v.verdict === 'finding' && !v.hit)) console.log(`  not found ${v.id}: ${v.steps.length} step(s); ${v.why.slice(0, 200)}`);
const wrong = verdicts.filter((v) => v.verdict !== 'finding' && v.hit);
const table = [
  ['the solver proves findings', found.length > 0, `${found.map((f) => f.id).join(', ')}; ${found.length} of ${rows.filter((r) => r.verdict === 'finding').length}`],
  ['and nothing that is none', wrong.length === 0, wrong.map((v) => `${v.id}: ${v.why}`).join('; ') || 'nothing'],
];
if (args.chrome) {
  const dir = mkdtempSync(join(tmpdir(), 'findings-'));
  for (const { id, finding } of found) writeFileSync(join(dir, `${id}.result.json`), JSON.stringify({ found: [finding] }));
  const out = join(dir, 'chrome.json');
  // Not waited for in place: the pages that Chrome opens are this process's to serve.
  const run = spawn(process.execPath, [join(here, '..', 'poc_chrome.mjs'), args.chrome, out, '--all', dir], { stdio: 'ignore' });
  const status = await new Promise((r) => run.on('close', r));
  const fired = JSON.parse(readFileSync(out, 'utf8'));
  table.push(['each found attack fires in Chrome', status === 0 && fired.length === found.length && fired.every((r) => r.fired),
              fired.map((r) => `${r.page} ${r.fired ? 'fired' : r.why}`).join('; ')]);
  rmSync(dir, { recursive: true, force: true });
}
server.closeAllConnections();
server.close();
report(table);
