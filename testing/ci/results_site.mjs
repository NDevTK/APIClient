// The project's page: the browser to download, from the nightly release (testing/ci/release.mjs), and one static view over the ci-results
// branch, deployed by .github/workflows/pages.yml.
//
//   node testing/ci/results_site.mjs <ci-results checkout with its history> <out dir>
//
// It reads the result files the workflows publish, ci/<revision>/test262*.md (.github/workflows/test262.yml),
// ci/<revision>/wpt*.md (.github/workflows/wpt.yml) and ci/<revision>/<os>-latest.md (testing/ci/report.sh), and from GitHub's own record
// the runs of .github/workflows/tests.yml, which write no file. It states nothing they do not hold: a revision with none is absent.
// Every string from a result is escaped.
import { execFileSync } from 'node:child_process';
import { existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { SYSTEMS, address, builds } from './release.mjs';

const [results, out] = process.argv.slice(2);
if (!results || !out) { console.error('usage: node testing/ci/results_site.mjs <ci-results checkout> <out dir>'); process.exit(2); }
const REPO = `${process.env.GITHUB_SERVER_URL || 'https://github.com'}/${process.env.GITHUB_REPOSITORY || 'NDevTK/APIClient'}`;
const git = (dir, args) => execFileSync('git', ['-C', dir, ...args], { encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'] }).trim();
const esc = (s) => String(s).replace(/[&<>"']/g, (c) => `&#${c.charCodeAt(0)};`);

const subject = (sha) => { try { return git('.', ['log', '-1', '--format=%s', sha]); } catch { return ''; } };
const when = (path) => git(results, ['log', '-1', '--format=%cI', '--', path]);
const field = (text, name) => (text.match(new RegExp(`^${name}: (.*)$`, 'm')) || [])[1] || '';

/* A test262 table's own summary, `<not passing>/<runs> errors` (testing/ci/test262_renderer_table.sh). */
function test262(sha, name) {
  const path = `ci/${sha}/${name}.md`;
  if (!existsSync(join(results, path))) return null;
  const text = readFileSync(join(results, path), 'utf8');
  const m = text.match(/^ {2}(\d+)\/(\d+) errors/m);
  const sum = m ? { ran: +m[2], bad: +m[1] } : null;
  return { sha, name, at: when(path), run: field(text, 'run').split(' ')[0], sum };
}

/* The tables of the web platform tests at a revision (testing/wpt/table.mjs), of runs that came to their end: a row for each directory. */
function webTests(sha) {
  return readdirSync(join(results, 'ci', sha)).filter((name) => /^wpt(-[a-z-]+)?\.md$/.test(name)).flatMap((name) => {
    const path = `ci/${sha}/${name}`, text = readFileSync(join(results, path), 'utf8');
    if (!/^ {2}\d+\/\d+ of what Chrome passes, in \d+ pages$/m.test(text)) return [];
    const rows = [...text.matchAll(/^\| ([^|]+) \| (\d+) \| (\d+) \| (\d+) \| \S+ \|$/gm)].map((m) => ({ name: m[1], pages: +m[2], have: +m[3], want: +m[4] }));
    return [{ sha, at: when(path), run: field(text, 'run').split(' ')[0], chrome: field(text, 'chrome'), rows }];
  });
}

function platform(sha, os) {
  const path = `ci/${sha}/${os}-latest.md`;
  if (!existsSync(join(results, path))) return null;
  const text = readFileSync(join(results, path), 'utf8');
  const steps = [...text.matchAll(/^## (.+)\ncommand: .*\n(?:.*\n)*?exit: (\d+)$/gm)].map(([, name, rc]) => ({ name, rc: +rc }));
  return { at: when(path), run: field(text, 'run').split(' ')[0], steps, closed: /^red steps: /m.test(text) };
}

/* The revisions main holds: a lane's run (tools/ghtest.mjs) is of unfinished work. */
const onMain = (sha) => { try { git('.', ['merge-base', '--is-ancestor', sha, 'HEAD']); return true; } catch { return false; } };
const shas = readdirSync(join(results, 'ci')).filter((d) => /^[0-9a-f]{40}$/.test(d) && onMain(d));
const T262 = [['test262-renderer', 'The JavaScript engine']];
const t262 = T262.map(([name]) => shas.map((sha) => test262(sha, name)).filter(Boolean).sort((a, b) => b.at.localeCompare(a.at)));
/* Each area that testing/wpt/areas.json names, with its newest table. */
const tables = shas.flatMap(webTests).sort((a, b) => b.at.localeCompare(a.at));
const named = Object.entries(JSON.parse(readFileSync(new URL('../wpt/areas.json', import.meta.url), 'utf8')).areas);
const within = (row, paths) => paths.some((path) => `/${row.name}/`.startsWith(path));
const areas = [...named, ['everything else', null]].map(([name, paths]) => {
  const inside = (row) => (paths ? within(row, paths) : !named.some(([, of]) => within(row, of)));
  const table = tables.find((t) => t.rows.some(inside)), rows = table ? table.rows.filter(inside) : [];
  return { name, table, rows, sum: ['pages', 'have', 'want'].map((key) => rows.reduce((n, row) => n + row[key], 0)) };
});
const OSES = ['ubuntu', 'windows', 'macos'];
const matrix = shas.map((sha) => ({ sha, os: OSES.map((o) => platform(sha, o)) })).filter((m) => m.os.some(Boolean))
  .map((m) => ({ ...m, at: m.os.filter(Boolean).map((p) => p.at).sort().pop() })).sort((a, b) => b.at.localeCompare(a.at));

/* The newest whole runs of every test, of revisions on main: how each system's job ended, and the steps that were red. */
const repo = (path) => JSON.parse(execFileSync('gh', ['api', `repos/${process.env.GITHUB_REPOSITORY || 'NDevTK/APIClient'}/${path}`], { encoding: 'utf8', maxBuffer: 1 << 26 }));
const github = (path) => repo(`actions/${path}`);
/* What testing/window_tests.mjs came to in a job, as it told GitHub: how many passed, were red and did not run. */
const counted = (job) => repo(`check-runs/${job.id}/annotations`).find((of) => of.title === 'Tests of the window')?.message;
const ended = github('workflows/tests.yml/runs?per_page=100&status=completed').workflow_runs.filter((run) => run.conclusion !== 'cancelled')
  .map((run) => ({ id: run.id, at: run.run_started_at, sha: run.display_title.split(' ')[1] })).filter((run) => /^[0-9a-f]{40}$/.test(run.sha) && onMain(run.sha));
const tests = ended.filter((run, i) => ended.findIndex((other) => other.sha === run.sha) === i).slice(0, 15).map((run) => {
  const { jobs } = github(`runs/${run.id}/jobs`);
  return { ...run, os: ['check (ubuntu', 'check (windows', 'window (ubuntu', 'window (windows'].map((name) => {
    const job = jobs.find((j) => j.name.startsWith(name));
    return job && { said: name.startsWith('window') ? counted(job) : undefined, run: job.html_url, closed: job.conclusion === 'success' || job.conclusion === 'failure',
      steps: job.steps.filter((step) => step.conclusion === 'success' || step.conclusion === 'failure').map((step) => ({ name: step.name, rc: Number(step.conclusion === 'failure') })) };
  }) };
});

const link = (sha) => `<a href="${REPO}/commit/${sha}"><code>${sha.slice(0, 9)}</code></a>`;
const day = (iso) => `<time datetime="${esc(iso)}">${esc(iso.slice(0, 16).replace('T', ' '))} UTC</time>`;
const utc = (iso) => new Date(iso).toISOString();
const num = (n) => n.toLocaleString('en-US');

const t262Section = `<div class="scroll"><table><thead><tr><th>Suite</th><th>Revision</th><th>Executions</th><th>Not passing</th></tr></thead><tbody>
${T262.map(([, label], i) => t262[i].slice(0, 5).map((t, j) => `<tr><td>${j ? '' : esc(label)}</td><td>${link(t.sha)} ${day(utc(t.at))}</td>` +
    (t.sum ? `<td class="num">${num(t.sum.ran)}</td><td class="num"><i class="v-${t.sum.bad ? 'FAIL' : 'PASS'}"></i><a href="${esc(t.run)}">${num(t.sum.bad)}</a></td>`
           : `<td colspan="2"><i class="v-OTHER"></i><a href="${esc(t.run)}">ended without a summary</a></td>`) + '</tr>').join('')
    || `<tr><td>${esc(label)}</td><td colspan="3" class="none">not run</td></tr>`).join('\n')}
</tbody></table></div>`;

const share = (have, want) => want ? `${(100 * have / want).toFixed(1)}%` : 'none';
const counts = ([pages, have, want]) => [share(have, want), num(have), num(want), num(pages)].map((n) => `<td class="num">${n}</td>`).join('');
const wptSection = areas.map(({ name, table, rows, sum }) => table
  ? `<details><summary><table><tr><td>${esc(name)}</td>${counts(sum)}</tr></table></summary>
<p class="soft">${link(table.sha)} ${day(utc(table.at))}, beside Chrome ${esc(table.chrome)}. <a href="${esc(table.run)}">The run</a></p>
<table>${rows.map((row) => `<tr><td>${esc(row.name)}</td>${counts([row.pages, row.have, row.want])}</tr>`).join('\n')}</table></details>`
  : `<table><tr><td>${esc(name)}</td><td class="none" colspan="4">not run</td></tr></table>`).join('\n');

const cell = (p) => {
  if (!p) return '<td class="none">not run</td>';
  const red = p.steps.filter((s) => s.rc !== 0);
  if (p.said) return `<td><i class="v-${red.length ? 'FAIL' : 'PASS'}"></i><a href="${esc(p.run)}">${esc(p.said)}</a></td>`;
  if (!p.closed) return `<td><i class="v-OTHER"></i><a href="${esc(p.run)}">ended early</a></td>`;
  return red.length ? `<td><i class="v-FAIL"></i><a href="${esc(p.run)}">fails: ${esc(red.map((s) => s.name).join(', '))}</a></td>`
                    : `<td><i class="v-PASS"></i><a href="${esc(p.run)}">all pass</a></td>`;
};

const systems = (names, rows) => `<div class="scroll"><table><thead><tr><th>Revision</th>${names.map((name) => `<th>${name}</th>`).join('')}</tr></thead><tbody>
${rows.map((m) => `<tr><td>${link(m.sha)} <span class="soft">${esc(subject(m.sha).slice(0, 80))}</span><br>${day(utc(m.at))}</td>${m.os.map(cell).join('')}</tr>`).join('\n')}
</tbody></table></div>`;

/* Each system's file, with the revision that it is of: one that did not open on its system last night is an older one. */
const have = builds();
const downloads = `<div class="gets">${Object.entries(SYSTEMS).map(([system, name]) => {
  const of = have[system];
  if (!of) return `<div class="get"><b>${esc(name)}</b><p class="none">no build yet</p></div>`;
  return `<div class="get"><b>${esc(name)}</b><p><a class="button" href="${esc(address(of.file))}">Download</a> <span class="soft">${(of.size / 1e6).toFixed(0)} MB</span></p>
<p class="soft">${link(of.revision)} ${day(of.at)}</p><p class="soft">SHA-256 <code class="sum">${esc(of.sha256)}</code></p></div>`;
}).join('\n')}</div>`;

const html = `<!doctype html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>APIClient</title><style>
:root{--page:#fff;--ink:#191919;--soft:#666;--line:#e7e7e7;--axis:#c2c2c2;--link:#0b57d0;color-scheme:light dark}
@media (prefers-color-scheme:dark){:root{--page:#191919;--ink:#efefef;--soft:#9c9c9c;--line:#303030;--axis:#474747;--link:#a8c7fa}}
body{margin:0 auto;padding:24px 16px 64px;max-width:1100px;background:var(--page);color:var(--ink);font:15px/1.5 system-ui,sans-serif}
h1{font-size:24px;margin:0 0 4px}h2{font-size:19px;margin:40px 0 8px}h3{font-size:15px;margin:28px 0 8px}
a{color:var(--link)}code{font:13px ui-monospace,monospace}p{margin:4px 0}.soft,.none,time{color:var(--soft)}
i{display:inline-block;width:10px;height:10px;border-radius:2px;margin-right:6px}
.v-PASS{background:#0aac23}.v-FAIL{background:#f18a59}.v-OTHER{background:var(--axis)}
.scroll{overflow-x:auto}
table{border-collapse:collapse;width:100%}th{text-align:left;font-weight:600;color:var(--soft);font-size:13px}
th,td{padding:6px 12px 6px 0;border-bottom:1px solid var(--line);vertical-align:top}.num{font-variant-numeric:tabular-nums}
.wpt{min-width:520px}.wpt table{table-layout:fixed}.wpt td,.wpt th{box-sizing:border-box}.wpt td:first-child,.wpt th:first-child{width:36%}.wpt summary{list-style:none;cursor:pointer}
.wpt summary td:first-child::before{content:"\\25B8";color:var(--soft);display:inline-block;width:16px}.wpt [open]>summary td:first-child::before{content:"\\25BE"}
.wpt details[open]{margin-bottom:24px}.wpt details>table td:first-child,.wpt details>p{padding-left:16px}
.gets{display:grid;grid-template-columns:repeat(auto-fit,minmax(260px,1fr));gap:16px;margin:12px 0}.get{border:1px solid var(--line);border-radius:8px;padding:16px;min-width:0}
.button{display:inline-block;padding:6px 16px;border-radius:6px;background:var(--link);color:var(--page);text-decoration:none;font-weight:600}.sum{overflow-wrap:anywhere;font-size:11px}
</style></head><body>
<h1>APIClient</h1><p>A web browser that maps a site's API and finds its script-injection holes. <a href="${REPO}">Source and guide</a></p>
<h2>Download</h2><p class="soft">Built each night from the newest code, and put here once it opened a page on its own system. Early software, for sites you may test. <a href="${REPO}#running-a-downloaded-build">How to start it</a></p>
${downloads}
<p class="soft">What follows is read from the runs' own result files on the ci-results branch. Built ${day(new Date().toISOString())}.</p>
<h2>Test262, the JavaScript standard's tests</h2>${t262Section}
<h2>Web platform tests, in the browser</h2><p class="soft">Of the subtests that Chrome passes by wpt.fyi, how many we pass. All are run each night after a change. A page that is compared with another as pictures counts as one.</p>
<div class="scroll"><div class="wpt"><table><thead><tr><th>Area</th><th>Share</th><th>We pass</th><th>Chrome passes</th><th>Pages</th></tr></thead></table>
${wptSection}</div></div>
<h2>Every test, for what landed</h2><p class="soft">Format, lints and the workspace's tests, and what a person does in the window: a test of that which cannot run on a system says so and is counted apart.</p>${systems(['Linux', 'Windows', 'The window on Linux', 'The window on Windows'], tests)}
<h2>Sandbox on three systems</h2><p class="soft">Started by hand: the workspace's tests, the sandbox probe and the wire comparison with Chrome.</p>${systems(['Linux', 'Windows', 'macOS'], matrix.slice(0, 5))}
</body></html>
`;
mkdirSync(out, { recursive: true });
writeFileSync(join(out, 'index.html'), html);
console.log(`${t262.flat().length} test262 run(s), ${areas.filter((a) => a.table).length} of ${areas.length} areas of WPT, ${tests.length} run(s) of every test, ${matrix.length} revision(s) on three systems, ${html.length} bytes`);
