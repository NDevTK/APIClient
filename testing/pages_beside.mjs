// The same pages in Chrome and in the host, whose server is asked and told by both: what each page says of itself, and each request with its headers, are
// lines that are compared.
"use strict";
import { spawn } from 'node:child_process';
import { mkdtempSync } from 'node:fs';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { removeProfile } from './chrome_launch.mjs';
import { killsLate } from './host_session.mjs';

/* What each page has: `say`, whose lines it tells the server at its end, `at`, an address of another host, and `wait`. */
const HELPS = `const told = [], say = (...of) => told.push(of.join(' '));
const at = (host, path) => 'http://' + host + '.localhost:' + location.port + path;
const wait = (ms) => new Promise((r) => setTimeout(r, ms));`;

/* The document that runs this script, as the page of a name, and goes to the next one, if it has one, once it told what it said. */
export const pageOf = (name, script, { helps = '', next } = {}) => `<!doctype html><title>${name}</title><body><script>${HELPS}
${helps}
(async () => { try { ${script} } catch (e) { say('threw', e.name, e.message); }
  await fetch('/told', { method: 'POST', body: JSON.stringify([${JSON.stringify(name)}, told]) }); ${next ? `location = '/${next}';` : ''} })();</script>`;

/* What the pages said and the server was asked, as `run` has a browser at an address until the page `last` told. */
async function told(run, { name: profiles, first, last, headers, answers }, isDone) {
  const all = new Map(), asked = [];
  let port, isOver = false;
  const plain = (of) => of.replaceAll(port, 'PORT').replaceAll(/PORT\/[0-9a-f-]{36}/g, 'PORT/UUID');
  const server = createServer((req, res) => {
    const url = new URL(req.url, 'http://x'), name = url.pathname.slice(1);
    if (name === 'told') {
      let body = '';
      return void req.on('data', (part) => { body += part; }).on('end', () => {
        const [who, said] = JSON.parse(plain(body));
        said.forEach((line, i) => all.set(`${who} ${i}`, line));
        res.end();
        isOver ||= who === last;
      });
    }
    if (name !== 'favicon.ico') {
      const said = headers.map((of) => `${of}=${req.headers[of] ?? '-'}`);
      asked.push(plain(`${req.method} ${req.headers.host} ${req.url} ${said.join(' ')}`));
    }
    const text = (kind, body, more = {}) => { res.writeHead(200, { 'content-type': kind, 'cache-control': 'no-store', ...more }); res.end(body); };
    return void answers(name, { url, req, res, port, text });
  });
  await new Promise((r) => server.listen(0, '127.0.0.1', r));
  port = String(server.address().port);
  const profile = mkdtempSync(join(tmpdir(), `${profiles}-`));
  const browser = run(profile, `http://a.localhost:${port}/${first}`);
  const ended = new Promise((r) => browser.on('close', (code, signal) => r(signal ?? String(code))));
  for (const end = Date.now() + 60000; !isOver && browser.exitCode === null && Date.now() < end;) await new Promise((r) => setTimeout(r, 100));
  await isDone(browser);
  browser.kill('SIGTERM');
  const late = killsLate(browser, 20000);
  const end = await ended;
  clearTimeout(late);
  server.closeAllConnections();
  server.close();
  await removeProfile(profile);
  return [all, asked.sort(), end];
}

/* Each more often than the other has it. */
const more = (a, b) => { const rest = [...b]; return a.filter((of) => { const i = rest.indexOf(of); if (i >= 0) rest.splice(i, 1); return i < 0; }); };

/* The rows of `report` of both, and the records of the solver: at least so many lines are said. `pages`: `name` of the profiles, the names of the `first`
   and the `last` page, the `headers` that are compared, `answers`, which has the name of what is asked for, and `solves`, a text that
   the solver is to say, however long that takes the machine, or false for none. `races`: whether a request may be missing, as it is in Chrome at times. */
export async function pagesBeside(args, pages, least) {
  const env = Object.fromEntries(Object.entries(process.env).filter(([k]) => !/^https?_proxy$/i.test(k)));
  const maps = 'MAP * 127.0.0.1', stdio = ['ignore', 'ignore', 'pipe'];
  const inChrome = (profile, address) => spawn(args.chrome, ['--headless', '--no-sandbox', '--no-first-run', '--no-proxy-server', '--disable-popup-blocking', `--user-data-dir=${profile}`, `--host-resolver-rules=${maps}`, address], { stdio, env });
  const [chrome, wanted] = await told(inChrome, pages, async () => {});
  let said = '';
  const inHost = (profile, address) => {
    const host = spawn(args.host, ['--user-data-dir', profile, '--disable-popup-blocking', ...(pages.solves === false ? ['--disable-solver'] : []), '--host-resolver-rules', maps, '--seed', address], { stdio, env });
    host.stderr.on('data', (of) => { said += of; });
    return host;
  };
  /* What the solver says, until it said `solves`, or where that is not given nothing for a while. */
  const isSolved = async () => {
    const nap = (ms) => new Promise((r) => setTimeout(r, ms));
    if (pages.solves === false) return;
    if (pages.solves) for (const until = Date.now() + 90000; !said.includes(pages.solves) && Date.now() < until;) await nap(500);
    else for (let n = -1, i = 0; n !== said.length && i < 12; i++) { n = said.length; await nap(4000); }
  };
  const [ours, asked, end] = await told(inHost, pages, isSolved);
  const rows = [...new Set([...chrome.keys(), ...ours.keys()])].map((what) => {
    const [want, got] = [chrome, ours].map((of) => of.get(what));
    return [what, want === got, want === got ? want : `Chrome ${want}, host ${got}`];
  });
  rows.push(['Chrome said something', chrome.size > least, `${chrome.size} lines, ${wanted.length} requests`]);
  const races = (of) => pages.races?.(of) ?? false;
  for (const of of more(wanted, asked)) rows.push(['a request of Chrome\'s', races(of), of]);
  for (const of of more(asked, wanted)) rows.push(['a request that Chrome does not make', races(of), of]);
  const broke = said.split('\n').filter((line) => /@(SOLVER|PAGE|WORKER|FRAME)GONE/.test(line));
  rows.push(['no renderer ended', broke.length === 0, broke.join(' ')]);
  rows.push(['the host ran to its end', end === '0', end]);
  const records = said.split('\n').filter((line) => line.startsWith('[host] @RECORD ')).map((line) => JSON.parse(line.slice(15)));
  return { rows, records, said };
}
