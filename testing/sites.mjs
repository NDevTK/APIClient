/* What the browser makes of real sites: each opened once, from a fresh profile, without a window, for so long, and what it said of it.
 *
 *   node testing/sites.mjs <programs> <out> [--seconds 60] [--at-once 2] [--chrome <binary>] [<name>=<address>]...
 *
 * <programs> is a directory of the three (out/, or what tools/getbuild.mjs fetched). Without addresses it takes those of
 * testing/sites.json. <out> has for each site <name>.log, what the host wrote, and <name>.result.json; <out>/sites.md is the table:
 *   calls      the endpoints that the page's own code asked on the visit
 *   learned    those that no request of the visit was for, which other paths compose and which are not sent; apart, requests of which
 *              no run determined where they go
 *   found      the attacks proven; gone, a process that ended before its time; threw and gaps, what stops scripts and is not built
 * With --chrome, the followed Chrome opens each address twice before, and `missing` and `more` are the requests that both of its loads
 * made and we did not, and ours that neither made, by method, origin and path.
 *
 * Sites answer each visit anew, so a number of one run is no measurement: what holds is a name (a crash, a gap, a request). A site that
 * answers 429 or asks programs to stay away leaves the list. */
import { spawn } from 'node:child_process';
import { createWriteStream, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { trustAnchorArgs } from '../tools/host_build.mjs';
import { solverResult } from './solver_result.mjs';

const usage = () => { console.error('usage: node testing/sites.mjs <programs> <out> [--seconds n] [--at-once n] [--chrome <binary>] [<name>=<address>]...'); process.exit(2); };
const opt = { seconds: 60, 'at-once': 2, chrome: null }, rest = [];
for (let i = 2; i < process.argv.length; i++) {
  const a = process.argv[i];
  if (!a.startsWith('--')) rest.push(a);
  else if (a.slice(2) in opt && process.argv[i + 1]) opt[a.slice(2)] = process.argv[++i];
  else usage();
}
const [programs, out, ...named] = rest;
if (!programs || !out || !existsSync(join(programs, 'apiclient-host')) || !named.every((n) => /^[A-Za-z0-9-]+=https?:\/\//.test(n))) usage();
const sites = named.length ? named.map((n) => ({ name: n.slice(0, n.indexOf('=')), url: n.slice(n.indexOf('=') + 1) }))
                           : JSON.parse(readFileSync(new URL('sites.json', import.meta.url), 'utf8')).sites;
mkdirSync(out, { recursive: true });

const pathOf = (method, address) => { const u = new URL(address); return `${method} ${u.origin}${u.pathname}`; };
/* What an endpoint takes: `{}` stands for one segment's part. */
const taking = (endpoint) => new RegExp(`^${endpoint.split('{}').map((t) => t.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')).join('[^/]+')}$`);

async function visit({ name, url }) {
  const profile = mkdtempSync(join(tmpdir(), 'sites-')), log = createWriteStream(join(out, name + '.log'));
  const host = spawn(join(resolve(programs), 'apiclient-host'), ['--user-data-dir', profile, ...trustAnchorArgs(), '--seed', url]);
  const solver = solverResult(), calls = new Set(), sent = new Set();
  let last = '', refused = null, panic = null;
  host.stderr.on('data', (d) => {
    log.write(d);
    const lines = (last + d).split('\n');
    last = lines.pop();
    for (const l of lines) {
      if (l.startsWith('@E ')) panic = l;
      const record = /^\[host\] (@[A-Z]+) (\{.*)$/.exec(l);
      if (!record) continue;
      const body = JSON.parse(record[2]);
      solver.take(record[1], body);
      if (record[1] === '@SEND') sent.add(pathOf(body.method, body.url));
      if (record[1] === '@SEED' && (body.status === 403 || body.status === 429)) refused = body.status;
      if (record[1] === '@OBSERVED' && body.kind === 'call' && !body.redirected) calls.add(body.endpoint);
    }
  });
  let code = null;
  const ended = new Promise((r) => host.on('close', (c, sig) => { code = sig ?? c; r(); }));
  const stop = setTimeout(() => host.kill('SIGTERM'), opt.seconds * 1000), kill = setTimeout(() => host.kill('SIGKILL'), (Number(opt.seconds) + 60) * 1000);
  await ended;
  clearTimeout(stop); clearTimeout(kill); log.end();
  rmSync(profile, { recursive: true, force: true });
  const said = solver.document();
  // SIGTERM is how it is told to end, and it does so by itself.
  if (code !== 0) said.gone.push(`the browser itself ended with ${code}: ${panic}`);
  const of = (kind) => new Set(said.records.filter((r) => r.kind === kind && r.provenance !== 'Observed').flatMap((r) => r.endpoints));
  const learned = [...of('Call')].filter((e) => { const takes = taking(e); return ![...calls].some((c) => takes.test(c)); });
  return { name, url, code, refused, calls: [...calls].sort(), learned: learned.sort(), apart: [...of('Undetermined')].sort(), sent: [...sent].sort(), solving: said.solving, units: said.units, found: said.found, gone: said.gone, threw: said.threw, gaps: said.gaps };
}

/* What Chrome asks for on two loads, each in a context of its own. A person's Chrome says that it has a head and is not driven. */
async function chromeAsks({ url }) {
  const { chromium } = createRequire(import.meta.url)('playwright');
  const proxy = process.env.HTTPS_PROXY ? { proxy: { server: process.env.HTTPS_PROXY } } : {};
  const browser = await chromium.launch({ executablePath: opt.chrome, args: ['--disable-blink-features=AutomationControlled'], ...proxy });
  const userAgent = `Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/${browser.version().split('.')[0]}.0.0.0 Safari/537.36`;
  const loads = [];
  for (let i = 0; i < 2; i++) {
    const context = await browser.newContext({ userAgent }), page = await context.newPage(), asked = new Set();
    context.on('request', (r) => { if (/^https?:/.test(r.url())) asked.add(pathOf(r.method(), r.url())); });
    await page.goto(url, { waitUntil: 'load', timeout: 60000 }).catch(() => {});
    await page.waitForTimeout(8000);
    loads.push(asked);
    await context.close();
  }
  await browser.close();
  return loads;
}

const done = [];
async function lane() {
  for (let site; (site = queue.shift());) {
    const loads = opt.chrome ? await chromeAsks(site) : null, s = await visit(site);
    if (loads) {
      const ours = new Set(s.sent);
      s.missing = [...loads[0]].filter((r) => loads[1].has(r) && !ours.has(r)).sort();
      s.more = s.sent.filter((r) => !loads[0].has(r) && !loads[1].has(r));
    }
    writeFileSync(join(out, site.name + '.result.json'), JSON.stringify(s, null, 1));
    done.push(s);
    console.log(`${s.name}: ${s.calls.length} calls, ${s.learned.length} learned and ${s.apart.length} apart in ${millions(s)}M units, ${s.found.length} found, ${s.gone.length} gone, ${s.threw.length} threw, ${s.gaps.length} gaps` +
                (loads ? `, ${s.missing.length} missing, ${s.more.length} more` : '') + (s.refused ? `, answered ${s.refused}` : ''));
  }
}
const millions = (s) => Math.round(s.units / 1e6);
const queue = [...sites];
await Promise.all(Array.from({ length: Number(opt['at-once']) }, lane));

done.sort((a, b) => sites.findIndex((s) => s.name === a.name) - sites.findIndex((s) => s.name === b.name));
const count = (of) => { const n = new Map(); for (const s of done) for (const w of new Set(s[of])) n.set(w, [...(n.get(w) ?? []), s.name]); return [...n].sort((a, b) => b[1].length - a[1].length); };
const cell = (t) => String(t).replace(/\|/g, '\\|').slice(0, 300);
const md = [`# Sites, ${opt.seconds} s each`, '', '| site | calls | learned | apart | million units | found | gone | threw | gaps |' + (opt.chrome ? ' missing | more |' : ''), '|---|---|---|---|---|---|---|---|---|' + (opt.chrome ? '---|---|' : ''),
  ...done.map((s) => `| ${s.name}${s.refused ? ` (${s.refused})` : ''} | ${s.calls.length} | ${s.learned.length} | ${s.apart.length} | ${millions(s)} | ${s.found.length} | ${s.gone.length} | ${s.threw.length} | ${s.gaps.length} |` + (opt.chrome ? ` ${s.missing.length} | ${s.more.length} |` : ''))];
for (const [of, what] of [['gone', 'Processes that ended before their time'], ['threw', 'What scripts threw'], ['gaps', 'What is not built']]) {
  md.push('', `## ${what}`, '', '| sites | which | what |', '|---|---|---|', ...count(of).map(([w, on]) => `| ${on.length} | ${on.join(', ')} | ${cell(w)} |`));
}
writeFileSync(join(out, 'sites.md'), md.join('\n') + '\n');
