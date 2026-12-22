// The results site: one static page over the ci-results branch, deployed by .github/workflows/pages.yml.
//
//   node testing/ci/results_site.mjs <ci-results checkout with its history> <out dir>
//
// It reads the result files the workflows publish, ci/<revision>/fixtures.md (testing/ci/fixture_table.sh) and
// ci/<revision>/wpt.md (testing/ci/wpt_table.sh), ci/<revision>/test262*.md (.github/workflows/test262.yml) and ci/<revision>/<os>-latest.md (testing/ci/report.sh), and states nothing they do not hold: a revision with no file is
// absent, and a document with no row is shown as one. Every string from a result is escaped, a page's own text among them.
import { execFileSync } from 'node:child_process';
import { existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

const [results, out] = process.argv.slice(2);
if (!results || !out) { console.error('usage: node testing/ci/results_site.mjs <ci-results checkout> <out dir>'); process.exit(2); }
const REPO = `${process.env.GITHUB_SERVER_URL || 'https://github.com'}/${process.env.GITHUB_REPOSITORY || 'NDevTK/APIClient'}`;
const git = (dir, args) => execFileSync('git', ['-C', dir, ...args], { encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'] }).trim();
const esc = (s) => String(s).replace(/[&<>"']/g, (c) => `&#${c.charCodeAt(0)};`);

const VERDICTS = [['ABORT', 'crash'], ['FAIL', 'fail'], ['TIMEOUT', 'timeout'], ['OTHER', 'no verdict']];
const kind = (v) => (v.startsWith('ABORT') ? 'ABORT' : v === 'FAIL' || v === 'TIMEOUT' ? v : 'OTHER');

const subject = (sha) => { try { return git('.', ['log', '-1', '--format=%s', sha]); } catch { return ''; } };
const when = (path) => git(results, ['log', '-1', '--format=%cI', '--', path]);
const field = (text, name) => (text.match(new RegExp(`^${name}: (.*)$`, 'm')) || [])[1] || '';

function fixtures(sha) {
  const path = `ci/${sha}/fixtures.md`;
  if (!existsSync(join(results, path))) return null;
  const text = readFileSync(join(results, path), 'utf8');
  const counts = [...text.matchAll(/^- (plain|replay) (\S+): (\d+)$/gm)].map(([, mode, v, n]) => ({ mode, v, n: +n }));
  const bad = [...text.matchAll(/^\| (plain|replay) \| (.*?) \| (.*?) \| (.*?) \| ?(.*?) ?\|$/gm)]
    .map(([, mode, doc, v, s, why]) => ({ mode, doc, v, s, why }));
  if (!counts.length) throw new Error(`${path} holds no count`);
  return { sha, at: when(path), run: field(text, 'run').split(' ')[0], counts, bad };
}

function wpt(sha) {
  const path = `ci/${sha}/wpt.md`;
  if (!existsSync(join(results, path))) return null;
  const text = readFileSync(join(results, path), 'utf8');
  const areas = [...text.matchAll(/^\| (\S+) \| (NO [A-Z]+|\d+) \| ?(\d*) ?\| ?(\d*) ?\| ?(\d*) ?\| ?(\d*) ?\| ?(\d*) ?\| ?(\d*) ?\|$/gm)]
    .map(([, area, runs, pass, fail, notrun, aborted, errored]) => ({ area, runs, pass: +pass, fail: +fail, notrun: +notrun, aborted: +aborted, errored: +errored }));
  if (!areas.length) throw new Error(`${path} holds no area`);
  return { sha, at: when(path), run: field(text, 'run').split(' ')[0], areas };
}

/* A test262 run's own summary: run-test262's `<errors>/<executions> errors`, or the browser runner's `ran` line. */
function test262(sha, name) {
  const path = `ci/${sha}/${name}.md`;
  if (!existsSync(join(results, path))) return null;
  const text = readFileSync(join(results, path), 'utf8');
  const m = text.match(/^ {2}(\d+)\/(\d+) errors/m), b = text.match(/^ {2}ran (\d+): (\d+) pass, (\d+) fail, (\d+) unscored/m);
  const sum = m ? { ran: +m[2], bad: +m[1] } : b ? { ran: +b[1], bad: +b[3] + +b[4] } : null;
  return { sha, name, at: when(path), run: field(text, 'run').split(' ')[0], sum };
}

function platform(sha, os) {
  const path = `ci/${sha}/${os}-latest.md`;
  if (!existsSync(join(results, path))) return null;
  const text = readFileSync(join(results, path), 'utf8');
  const steps = [...text.matchAll(/^## (.+)\ncommand: .*\n(?:.*\n)*?exit: (\d+)$/gm)].map(([, name, rc]) => ({ name, rc: +rc }));
  return { at: when(path), run: field(text, 'run').split(' ')[0], steps, closed: /^red steps: /m.test(text) };
}

/* The revisions main holds: a lane's own run (engine/lanepush.mjs) is of unfinished work and of the documents it named. */
const onMain = (sha) => { try { git('.', ['merge-base', '--is-ancestor', sha, 'HEAD']); return true; } catch { return false; } };
const shas = readdirSync(join(results, 'ci')).filter((d) => /^[0-9a-f]{40}$/.test(d) && onMain(d));
const runs = shas.map(fixtures).filter(Boolean).sort((a, b) => a.at.localeCompare(b.at));
/* In the order of the revisions, since a run of an older one may finish last. */
const committed = (sha) => { try { return git('.', ['log', '-1', '--format=%ct', sha]); } catch { return '0'; } };
const wpts = shas.map(wpt).filter(Boolean).map((w) => ({ ...w, order: +committed(w.sha) })).sort((a, b) => a.order - b.order);
const T262 = [['test262', 'Language and built-ins, under forced time travel'], ['test262-intl', 'Intl, in a page']];
const t262 = T262.map(([name]) => shas.map((sha) => test262(sha, name)).filter(Boolean).sort((a, b) => b.at.localeCompare(a.at)));
const OSES = ['ubuntu', 'windows', 'macos'];
const matrix = shas.map((sha) => ({ sha, os: OSES.map((o) => platform(sha, o)) })).filter((m) => m.os.some(Boolean))
  .map((m) => ({ ...m, at: m.os.filter(Boolean).map((p) => p.at).sort().pop() })).sort((a, b) => b.at.localeCompare(a.at));

const link = (sha) => `<a href="${REPO}/commit/${sha}"><code>${sha.slice(0, 9)}</code></a>`;
const day = (iso) => `<time datetime="${esc(iso)}">${esc(iso.slice(0, 16).replace('T', ' '))} UTC</time>`;
const utc = (iso) => new Date(iso).toISOString();
const sum = (r, f) => r.counts.filter(f).reduce((n, c) => n + c.n, 0);

/* How many of the runs up to the last one, without a gap, a document was not a pass in. */
function streak(b) {
  let n = 0;
  for (let i = runs.length - 1; i >= 0 && runs[i].bad.some((x) => x.mode === b.mode && x.doc === b.doc); i--) n++;
  return n;
}

/* One column a run, its documents that did not pass stacked by verdict. */
function history() {
  const shown = runs.slice(-40), W = 22, H = 150;
  const by = shown.map((r) => VERDICTS.map(([k]) => r.bad.filter((b) => kind(b.v) === k).length));
  const top = Math.max(1, ...by.map((c) => c.reduce((a, b) => a + b, 0)));
  const bars = shown.map((r, i) => {
    let y = H;
    const parts = VERDICTS.map(([k, label], j) => {
      if (!by[i][j]) return '';
      const h = Math.max(3, (by[i][j] / top) * (H - 14));
      y -= h;
      return `<rect class="v-${k}" x="${i * W + 4}" y="${y.toFixed(1)}" width="${W - 8}" height="${Math.max(1, h - 2).toFixed(1)}" rx="2"/>`;
    }).join('');
    const tip = `${r.sha.slice(0, 9)}, ${utc(r.at).slice(0, 16).replace('T', ' ')} UTC\n` +
      VERDICTS.map(([, label], j) => `${label}: ${by[i][j]}`).join('\n');
    const total = by[i].reduce((a, b) => a + b, 0);
    const text = i === shown.length - 1 ? `<text x="${i * W + W / 2}" y="${Math.max(10, y - 4).toFixed(1)}" text-anchor="middle">${total}</text>` : '';
    return `<g><title>${esc(tip)}</title><rect class="hit" x="${i * W}" y="0" width="${W}" height="${H}"/>${parts}${text}</g>`;
  }).join('');
  return `<div class="scroll"><svg role="img" aria-label="Documents that did not pass, by run" width="${shown.length * W + 8}" height="${H + 2}">` +
    `<line class="axis" x1="0" x2="${shown.length * W + 8}" y1="${H + 0.5}" y2="${H + 0.5}"/>${bars}</svg></div>`;
}

const legend = VERDICTS.map(([k, label]) => `<span><i class="v-${k}"></i>${label}</span>`).join('');
const last = runs[runs.length - 1];
const tile = (n, label, k) => `<div class="tile"><b>${n}</b><span>${k ? `<i class="v-${k}"></i>` : ''}${label}</span></div>`;

const fixtureSection = !last ? '<p>No run has published its documents yet.</p>' : `
<p>${link(last.sha)} ${esc(subject(last.sha))}<br>${day(utc(last.at))} · <a href="${esc(last.run)}">run</a></p>
<div class="tiles">${tile(sum(last, (c) => c.mode === 'plain' && c.v === 'PASS'), 'documents pass')}
${VERDICTS.map(([k, label]) => tile(last.bad.filter((b) => b.mode === 'plain' && kind(b.v) === k).length, label, k)).join('')}
${tile(`${sum(last, (c) => c.mode === 'replay' && c.v === 'PASS')} of ${sum(last, (c) => c.mode === 'replay')}`, 'pass park and resume')}</div>
<h3>Not passing, by run</h3><p class="legend">${legend}</p>${history()}
<h3>Not passing at the last run</h3>
<label>Filter <input id="q" type="search" autocomplete="off"></label>
<div class="scroll"><table id="bad"><thead><tr><th>Document</th><th>Mode</th><th>Verdict</th><th>Runs in a row</th><th>Why</th></tr></thead><tbody>
${last.bad.map((b) => `<tr><td><code>${esc(b.doc)}</code></td><td>${b.mode === 'plain' ? 'run' : 'park and resume'}</td>` +
    `<td class="verdict"><i class="v-${kind(b.v)}"></i>${esc(VERDICTS.find(([k]) => k === kind(b.v))[1])}</td><td class="num">${streak(b)}</td>` +
    `<td class="why">${esc(b.why)}</td></tr>`).join('\n')}
</tbody></table></div>`;

/* Each area's newest reading beside the one before it: a run may cover a few areas only. */
const areas = [...new Set(wpts.flatMap((w) => w.areas.map((a) => a.area)))].sort().map((area) => {
  const [last, prev] = wpts.flatMap((w) => w.areas.filter((a) => a.area === area).map((a) => ({ ...a, sha: w.sha, run: w.run }))).reverse();
  return { ...last, change: prev ? last.pass - prev.pass : 0 };
});
const all = (k) => areas.reduce((n, a) => n + (+a[k] || 0), 0);
const signed = (n) => (n ? ` <span class="soft">${n > 0 ? '+' : '\u2212'}${Math.abs(n)}</span>` : '');
const num = (n) => n.toLocaleString('en-US');
const wptSection = !areas.length ? '<p>No run has published them yet.</p>' : `
<div class="tiles">${tile(num(all('pass')), 'subtests pass')}${tile(num(all('fail')), 'fail', 'FAIL')}${tile(num(all('notrun')), 'not run', 'OTHER')}
${tile(`${num(all('aborted'))} of ${num(all('runs'))}`, 'test files stopped early', 'ABORT')}</div>
<p class="soft">Each area at the newest revision that ran it, with its change in passes. A test file that stopped early counts only the subtests it reached.</p>
<div class="scroll"><table><thead><tr><th>Area</th><th>Files</th><th>Pass</th><th>Fail</th><th>Not run</th><th>Stopped early</th><th>Revision</th></tr></thead><tbody>
${areas.map((a) => `<tr><td><code>${esc(a.area)}</code></td>` + (/^NO/.test(a.runs) ? '<td colspan="5"><i class="v-OTHER"></i>no result</td>'
    : `<td class="num">${num(+a.runs)}</td><td class="num">${num(a.pass)}${signed(a.change)}</td><td class="num">${num(a.fail)}</td><td class="num">${num(a.notrun)}</td><td class="num">${num(a.aborted)}</td>`)
    + `<td>${link(a.sha)} <a href="${esc(a.run)}">run</a></td></tr>`).join('\n')}
</tbody></table></div>`;

const t262Section = `<div class="scroll"><table><thead><tr><th>Suite</th><th>Revision</th><th>Executions</th><th>Not passing</th></tr></thead><tbody>
${T262.map(([, label], i) => t262[i].slice(0, 5).map((t, j) => `<tr><td>${j ? '' : esc(label)}</td><td>${link(t.sha)} ${day(utc(t.at))}</td>` +
    (t.sum ? `<td class="num">${num(t.sum.ran)}</td><td class="num"><i class="v-${t.sum.bad ? 'FAIL' : 'PASS'}"></i><a href="${esc(t.run)}">${num(t.sum.bad)}</a></td>`
           : `<td colspan="2"><i class="v-OTHER"></i><a href="${esc(t.run)}">ended without a summary</a></td>`) + '</tr>').join('')
    || `<tr><td>${esc(label)}</td><td colspan="3" class="none">not run</td></tr>`).join('\n')}
</tbody></table></div>`;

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
.tiles{display:flex;flex-wrap:wrap;gap:8px 32px;margin:16px 0}.tile b{display:block;font-size:28px;line-height:1.2;font-weight:600}
.tile span,.legend{color:var(--soft);font-size:13px}.legend span{margin-right:16px}
i{display:inline-block;width:10px;height:10px;border-radius:2px;margin-right:6px}
.v-PASS{background:#0aac23;fill:#0aac23}.v-ABORT{background:#dc3c3d;fill:#dc3c3d}.v-FAIL{background:#f18a59;fill:#f18a59}
.v-TIMEOUT{background:#fbb315;fill:#fbb315}.v-OTHER{background:var(--axis);fill:var(--axis)}
.scroll{overflow-x:auto}svg text{font:12px system-ui,sans-serif;fill:var(--soft)}.hit{fill:transparent}g:hover .hit{fill:var(--line)}.axis{stroke:var(--axis)}
table{border-collapse:collapse;width:100%}th{text-align:left;font-weight:600;color:var(--soft);font-size:13px}
th,td{padding:6px 12px 6px 0;border-bottom:1px solid var(--line);vertical-align:top}.verdict{white-space:nowrap}.num{font-variant-numeric:tabular-nums}
.why{font:12px/1.45 ui-monospace,monospace;color:var(--soft);min-width:320px;overflow-wrap:anywhere}
input{font:inherit;padding:4px 8px;border:1px solid var(--axis);border-radius:4px;background:var(--page);color:var(--ink);margin:0 0 8px 4px}
</style></head><body>
<h1>APIClient test results</h1><p class="soft">Read from the runs' own result files on the ci-results branch. Built ${day(new Date().toISOString())}.</p>
<h2>Fixture documents</h2>${fixtureSection}
<h2>Web platform tests</h2>${wptSection}
<h2>Test262, the JavaScript standard's tests</h2>${t262Section}
<h2>Host on each system</h2><p class="soft">Format, lints, the workspace's tests, the sandbox probe and the wire comparison with Chrome.</p>
<div class="scroll"><table><thead><tr><th>Revision</th><th>Linux</th><th>Windows</th><th>macOS</th></tr></thead><tbody>
${matrix.slice(0, 25).map((m) => `<tr><td>${link(m.sha)} <span class="soft">${esc(subject(m.sha).slice(0, 80))}</span><br>${day(utc(m.at))}</td>${m.os.map(cell).join('')}</tr>`).join('\n')}
</tbody></table></div>
<script>const q=document.getElementById('q');if(q)q.oninput=()=>{const s=q.value.toLowerCase();for(const r of document.querySelectorAll('#bad tbody tr'))r.hidden=!r.textContent.toLowerCase().includes(s)}</script>
</body></html>
`;
mkdirSync(out, { recursive: true });
writeFileSync(join(out, 'index.html'), html);
console.log(`${runs.length} fixture run(s), ${wpts.length} web-platform-tests run(s), ${matrix.length} revision(s) on the systems, ${html.length} bytes`);
