/* What the solver finds of holes that are known: each of testing/published_holes.mjs is opened in the host as a person opens it, at the version with the
 * hole and at the one without, and what the solver then says it proved is set beside the advisory.
 *
 *   node testing/findings/published.mjs --dir <directory> [--host <apiclient-host>] [--chrome <binary>] [--rows <name>,<name>] [--units 100]
 *
 * <directory> keeps the archives. With --chrome the advisory's own proof is performed first, in real Chrome on both versions: a row whose proof does not
 * fire where the hole is, or fires where it is not, says nothing of the solver, and the run ends with 1. With --host each page has as many millions of
 * units of work, and the units at which a finding came are said. A finding at a version without the hole is red until somebody has looked at it.
 * What the solver said of each is in <directory>/<name>-<version>.said.json. */
"use strict";
import { spawn } from 'node:child_process';
import { existsSync, mkdtempSync, mkdirSync, readFileSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { createHash } from 'node:crypto';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { dirname, extname, join, resolve, sep } from 'node:path';
import { fileURLToPath } from 'node:url';
import { named } from '../app_server.mjs';
import { hostArguments, hostSession } from '../host_session.mjs';
import { prepared } from '../published_apps.mjs';
import { solverResult } from '../solver_result.mjs';
import { HOLES } from '../published_holes.mjs';

const here = dirname(fileURLToPath(import.meta.url));
const args = hostArguments('findings/published.mjs', ['dir'], ' [--host <apiclient-host>] [--chrome <binary>] [--rows <name>,<name>] [--units <millions>]');
mkdirSync(args.dir, { recursive: true });
const names = args.rows?.split(',') ?? Object.keys(HOLES);
if (!names.every((name) => name in HOLES)) throw new Error(`the rows are ${Object.keys(HOLES).join(', ')}`);

const TYPES = { '.html': 'text/html', '.js': 'text/javascript', '.css': 'text/css', '.json': 'application/json', '.svg': 'image/svg+xml', '.png': 'image/png',
  '.md': 'text/markdown', '.woff2': 'font/woff2', '.woff': 'font/woff' };
/* What the app's own server gives: its files, what it answers at other addresses, and its page where that stands at many. */
function serving(site, { answers = {}, shell }) {
  return createServer((req, res) => {
    const path = named(req.url);
    if (path === undefined) return res.writeHead(400).end();
    let file = join(site, path);
    if (existsSync(file) && statSync(file).isDirectory()) file = join(file, 'index.html');
    if (!existsSync(file) && shell?.test(path)) file = join(site, 'index.html');
    if (file.startsWith(site + sep) && existsSync(file)) {
      res.writeHead(200, { 'content-type': TYPES[extname(file)] ?? 'application/octet-stream' });
      return res.end(readFileSync(file));
    }
    const says = answers[`${req.method} ${path}`];
    res.writeHead(says === undefined ? 404 : 200, { 'content-type': 'application/json' });
    return res.end(JSON.stringify(says ?? { message: 'Not found' }));
  });
}

/* The object that a text of JSON has, or none. */
const read = (text) => {
  try { return Object(JSON.parse(text)); } catch { return undefined; }
};
/* RFC 6455: answers each message of a page's by what its server says to that. One that is longer than 64 KB, comes in pieces or is no JSON ends it. */
function sockets(server, says) {
  server.on('upgrade', (req, socket) => {
    const accepts = createHash('sha1').update(`${req.headers['sec-websocket-key']}258EAFA5-E914-47DA-95CA-C5AB0DC85B11`).digest('base64');
    const asked = req.headers['sec-websocket-protocol'];
    socket.write(`HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: ${accepts}\r\n${asked ? `Sec-WebSocket-Protocol: ${asked}\r\n` : ''}\r\n`);
    socket.on('error', () => { /* the page is gone */ });
    let held = Buffer.alloc(0);
    socket.on('data', (data) => {
      held = Buffer.concat([held, data]);
      while (held.length >= 6) {
        const short = held[1] & 0x7F, from = short === 126 ? 8 : 6, length = short === 126 ? held.readUInt16BE(2) : short;
        if (held[0] !== 0x81 || short === 127) return socket.end();
        if (held.length < from + length) return undefined;
        const mask = held.subarray(from - 4, from), text = Buffer.from(held.subarray(from, from + length).map((byte, i) => byte ^ mask[i % 4])).toString();
        held = held.subarray(from + length);
        const message = read(text);
        if (message === undefined) return socket.end();
        for (const reply of says(message)) {
          const bytes = Buffer.from(JSON.stringify(reply));
          if (bytes.length > 125) throw new Error('a reply is one short frame');
          socket.write(Buffer.concat([Buffer.from([0x81, bytes.length]), bytes]));
        }
      }
      return undefined;
    });
  });
}

/* Runs this with the site of each version on a server of its own, whose origin it is given. */
async function served(name, run) {
  const hole = HOLES[name], all = [];
  try {
    for (const [at, [version, archives]] of Object.entries(hole.versions).entries()) {
      const site = resolve(join(prepared(`${name}-${version}`, args.dir, { archives, site: hole.site }), 'site'));
      const server = serving(site, hole);
      if (hole.socket) sockets(server, hole.socket);
      await new Promise((done) => server.listen(0, '127.0.0.1', done));
      all.push({ name, version, isOpen: at === 0, server, origin: `http://127.0.0.1:${server.address().port}` });
    }
    return await run(all);
  } finally {
    for (const { server } of all) { server.closeAllConnections(); server.close(); }
  }
}

/* The steps with the site's origin in them. */
const steps = (attack, origin) => JSON.parse(JSON.stringify(attack), (_, of) => (typeof of === 'string' ? of.replace(/^\$(?=\/)/, origin) : of));

/* Whether each of these attacks fires in real Chrome: by its page, true or why not. */
async function fires(attacks) {
  const dir = mkdtempSync(join(tmpdir(), 'findings-')), out = join(dir, 'chrome.json');
  for (const { page, ...finding } of attacks) writeFileSync(join(dir, `${page}.result.json`), JSON.stringify({ found: [finding] }));
  const env = Object.fromEntries(Object.entries(process.env).filter(([name]) => !/^https?_proxy$/i.test(name)));
  const run = spawn(process.execPath, [join(here, '..', 'poc_chrome.mjs'), args.chrome, out, '--all', dir], { stdio: 'ignore', env });
  await new Promise((done) => run.on('close', done));
  const rows = JSON.parse(readFileSync(out, 'utf8'));
  rmSync(dir, { recursive: true, force: true });
  return new Map(rows.map((r) => [r.page, r.fired || (r.why ?? 'it did not fire')]));
}

let isRed = false;
/* What it was, in a line of the table. */
const why = (error) => String(error?.message ?? error).split('\n')[0].slice(0, 160);
/* The same with a row whose site cannot be made or served: that is said of it, and the next has its turn. */
async function each(name, run, says) {
  try { await served(name, run); } catch (error) {
    isRed = true;
    says(why(error));
  }
}

if (args.chrome) {
  for (const name of names) {
    await each(name, async (all) => {
      const { attack, way } = HOLES[name];
      const said = await fires(all.map(({ version, origin }) => ({ page: `${name}-${version}`, sink: 'the advisory', source: way, attack: steps(attack, origin) })));
      for (const { version, isOpen } of all) {
        const how = said.get(`${name}-${version}`), isRight = (how === true) === isOpen;
        isRed ||= !isRight;
        console.log(`${isRight ? 'ok   ' : 'WRONG'} ${name} ${version}: the proof ${how === true ? 'fired' : `did not fire: ${how.slice(0, 300)}`}`);
      }
    }, (error) => console.log(`NOT PERFORMED ${name}: ${error}`));
  }
}

const MINUTES = 20;
const units = Number(args.units ?? 100);
/* What the solver came to with the page as a person opens it: what it found, each with the units until then, the requests that an attacker sends elsewhere,
 * and what else it says of the page. */
async function solved({ origin }, visit) {
  const solver = solverResult(), reached = [];
  let done = false, isStopped = false;
  const session = await hostSession(args, origin + visit, { solves: true, extra: ['--solver-work', String(units)], done: () => done, ms: MINUTES * 60000, line: (name, body) => {
    solver.take(name, body);
    if (name === '@REACHED') reached.push(body);
    /* The machine has no memory left for it. */
    isStopped ||= name === '@SOLVERROOM';
    done ||= isStopped || name === '@SOLVED' || name === '@SOLVERGONE' || name === '@SOLVING' && !body.solved;
  } });
  return { ...solver.document(), reached, isStopped, code: session.code, ended: session.held };
}

if (args.host) {
  const table = [];
  for (const name of names) {
    await each(name, async (all) => {
      const { visit, way, replies, isHeldBack } = HOLES[name];
      for (const of of all) {
        const page = `${name}-${of.version}`;
        let said;
        /* One that cannot be measured says so in its own row, and the next has its turn. */
        try { said = await solved(of, visit); } catch (error) {
          isRed = true;
          table.push([name, of.version, way, 'NOT MEASURED', `the measure ended: ${why(error)}`]);
          console.log(table.at(-1).join(' | '));
          continue;
        }
        writeFileSync(join(args.dir, `${page}.said.json`), JSON.stringify(said));
        const own = said.found.map((finding, at) => ({ page: `${page}-${at}`, ...finding }));
        const fired = args.chrome && own.length ? await fires(own) : new Map();
        const first = said.found.toSorted((a, b) => a.units - b.units)[0];
        /* That the page asks a server of the attacker's is a step on the way, and no finding. */
        const asks = replies && said.reached.some(({ attack }) => attack.some((step) => step.step === 'open'));
        /* A solver that ended before its work says nothing by what it did not find. */
        const isWhole = !said.isStopped && said.ended && !said.gone.length, none = of.isOpen ? 'not found' : 'nothing';
        const verdict = said.found.length ? (of.isOpen ? 'found' : 'FOUND AT THE CLEAN ONE') : isWhole ? none : 'NOT MEASURED';
        table.push([name, of.version, way, verdict]
          /* What was found is in the directory alone: it may be a hole that nobody was told of. */
          .concat(first ? [`at ${(first.units / 1e6).toFixed(1)}M units`] : [`after ${(said.units / 1e6).toFixed(0)}M units`],
            fired.size ? [`${[...fired.values()].filter((how) => how === true).length} of ${fired.size} fire in Chrome`] : [],
            asks ? ['the page asks a server of the attacker\'s'] : [], isHeldBack ? ['held back'] : [],
            said.isStopped ? ['no memory was left for the solver'] : said.ended ? [] : [`stopped after ${MINUTES} minutes`], said.gone.length ? [`the solver ended: ${said.gone[0].slice(0, 160)}`] : []));
        console.log(table.at(-1).join(' | '));
        isRed ||= !isWhole || !of.isOpen && said.found.length > 0 || said.code !== '0';
      }
    }, (error) => {
      const done = new Set(table.filter((row) => row[0] === name).map((row) => row[1]));
      for (const version of Object.keys(HOLES[name].versions).filter((of) => !done.has(of))) {
        table.push([name, version, HOLES[name].way, 'NOT MEASURED', `the measure ended: ${error}`]);
        console.log(table.at(-1).join(' | '));
      }
    });
  }
  const count = (verdict) => table.filter((row) => row[3] === verdict).length;
  const [found, clean] = [count('found'), count('FOUND AT THE CLEAN ONE')];
  console.log(`${found} of ${found + count('not found')} holes found in ${units}M units each; ${clean} of ${clean + count('nothing')} clean versions with a finding; ${count('NOT MEASURED')} not measured`);
  console.log('No row has window.name, a referrer or a value that the page stored before as its way in: testing/findings/rows.json has those.');
}
process.exitCode = isRed ? 1 : 0;
