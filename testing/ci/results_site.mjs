// The results site: one static page over the ci-results branch, deployed by .github/workflows/pages.yml.
//
//   node testing/ci/results_site.mjs <ci-results checkout with its history> <out dir>
//
// It reads the result files the workflows publish, ci/<revision>/test262*.md (.github/workflows/test262.yml), ci/<revision>/wpt.md
// (.github/workflows/wpt.yml) and ci/<revision>/<os>-latest.md (testing/ci/report.sh), and states nothing they do not hold: a revision with no file is absent.
// Every string from a result is escaped.
import { execFileSync } from 'node:child_process';
import { existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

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

/* A table of the web platform tests: `<we pass>/<Chrome passes> of what Chrome passes, in <n> pages` (testing/wpt/table.mjs). */
function wpt(sha) {
  const path = `ci/${sha}/wpt.md`;
  if (!existsSync(join(results, path))) return null;
  const text = readFileSync(join(results, path), 'utf8');
  const m = text.match(/^ {2}(\d+)\/(\d+) of what Chrome passes, in (\d+) pages$/m);
  return { sha, at: when(path), run: field(text, 'run').split(' ')[0], chrome: field(text, 'chrome'), sum: m && { have: +m[1], want: +m[2], pages: +m[3] } };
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
const T262 = [['test262-renderer', 'The new JavaScript engine']];
const t262 = T262.map(([name]) => shas.map((sha) => test262(sha, name)).filter(Boolean).sort((a, b) => b.at.localeCompare(a.at)));
const webTests = shas.map(wpt).filter(Boolean).sort((a, b) => b.at.localeCompare(a.at));
const OSES = ['ubuntu', 'windows', 'macos'];
const matrix = shas.map((sha) => ({ sha, os: OSES.map((o) => platform(sha, o)) })).filter((m) => m.os.some(Boolean))
  .map((m) => ({ ...m, at: m.os.filter(Boolean).map((p) => p.at).sort().pop() })).sort((a, b) => b.at.localeCompare(a.at));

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

const wptSection = webTests.length ? `<div class="scroll"><table><thead><tr><th>Revision</th><th>Pages</th><th>We pass</th><th>Chrome passes</th><th>Share</th></tr></thead><tbody>
${webTests.slice(0, 10).map((t) => `<tr><td>${link(t.sha)} ${day(utc(t.at))}</td>` + (t.sum
    ? `<td class="num">${num(t.sum.pages)}</td><td class="num">${num(t.sum.have)}</td><td class="num">${num(t.sum.want)} <span class="soft">Chrome ${esc(t.chrome)}</span></td><td class="num"><a href="${esc(t.run)}">${(100 * t.sum.have / t.sum.want).toFixed(1)}%</a></td>`
    : `<td colspan="4"><i class="v-OTHER"></i><a href="${esc(t.run)}">did not end whole</a></td>`) + '</tr>').join('\n')}
</tbody></table></div>` : '<p class="none">not run</p>';

const cell = (p) => {
  if (!p) return '<td class="none">not run</td>';
  const red = p.steps.filter((s) => s.rc !== 0);
  if (!p.closed) return `<td><i class="v-OTHER"></i><a href="${esc(p.run)}">ended early</a></td>`;
  return red.length ? `<td><i class="v-FAIL"></i><a href="${esc(p.run)}">fails: ${esc(red.map((s) => s.name).join(', '))}</a></td>`
                    : `<td><i class="v-PASS"></i><a href="${esc(p.run)}">all ${p.steps.length} steps pass</a></td>`;
};

const html = `<!doctype html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>APIClient test results</title><style>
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
</style></head><body>
<h1>APIClient test results</h1><p class="soft">Read from the runs' own result files on the ci-results branch. Built ${day(new Date().toISOString())}.</p>
<h2>Test262, the JavaScript standard's tests</h2>${t262Section}
<h2>Web platform tests, in the browser</h2><p class="soft">Subtests that Chrome passes by wpt.fyi, and how many of those we pass. Pages compared as pictures are not run yet.</p>${wptSection}
<h2>Host on each system</h2><p class="soft">Format, lints, the workspace's tests, the sandbox probe and the wire comparison with Chrome.</p>
<div class="scroll"><table><thead><tr><th>Revision</th><th>Linux</th><th>Windows</th><th>macOS</th></tr></thead><tbody>
${matrix.slice(0, 25).map((m) => `<tr><td>${link(m.sha)} <span class="soft">${esc(subject(m.sha).slice(0, 80))}</span><br>${day(utc(m.at))}</td>${m.os.map(cell).join('')}</tr>`).join('\n')}
</tbody></table></div>
</body></html>
`;
mkdirSync(out, { recursive: true });
writeFileSync(join(out, 'index.html'), html);
console.log(`${t262.flat().length} test262 run(s), ${webTests.length} WPT run(s), ${matrix.length} revision(s) on the systems, ${html.length} bytes`);
