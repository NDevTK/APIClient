/* The table of a run of the web platform tests beside Chrome's own (testing/wpt/chrome_run.mjs), as a result file for ci-results.
 *
 *   node testing/wpt/table.mjs <chrome.json> <chrome version> <wpt revision> <run.jsonl>...
 *
 * What is counted is what Chrome passes: of each page as many subtests as Chrome passes there, and of those how many we do. So a test
 * of what Chrome does not have is no lack of ours, and one that only we pass is no gain. */
import { readFileSync } from 'node:fs';
import { execFileSync } from 'node:child_process';

const [chromeFile, version, revision, ...files] = process.argv.slice(2);
if (!files.length) { console.error('usage: node testing/wpt/table.mjs <chrome.json> <chrome version> <wpt revision> <run.jsonl>...'); process.exit(2); }
const chrome = JSON.parse(readFileSync(chromeFile, 'utf8'));
const lines = files.flatMap((f) => readFileSync(f, 'utf8').split('\n').filter(Boolean).map((l) => JSON.parse(l)));
const pages = lines.filter((l) => l.test), closings = lines.filter((l) => l.left);
const ends = {}, areas = new Map(), crashes = new Map(), large = [], sum = { want: 0, have: 0, unknown: 0 };
const areaOf = (test) => { const p = test.split('/'); return p[1] === 'css' || p[1] === 'html' ? `${p[1]}/${p[2]}` : p[1]; };
const pagesOf = (map, key) => { if (!map.has(key)) map.set(key, []); return map.get(key); };
for (const page of pages) {
  ends[page.end] = (ends[page.end] ?? 0) + 1;
  if (page.end === 'CRASH') pagesOf(crashes, String(page.why).replace(/\s+/g, ' ').slice(0, 200)).push(page.test);
  if (page.end === 'MEMORY') large.push(page);
  const theirs = chrome[page.test];
  if (!theirs) { sum.unknown++; continue; }
  const want = page.crash || page.picture ? Number(theirs.s === 'P') : theirs.c[0], have = Math.min(page.passed, want);
  sum.want += want; sum.have += have;
  const area = areas.get(areaOf(page.test)) ?? { want: 0, have: 0, pages: 0 };
  area.want += want; area.have += have; area.pages++;
  areas.set(areaOf(page.test), area);
}
const share = (have, want) => (want ? `${(100 * have / want).toFixed(1)}%` : '-'), text = (s) => String(s).replace(/\|/g, '\\|').replace(/`/g, "'");
const env = process.env, whole = closings.length === files.length && closings.reduce((n, c) => n + c.pages, 0) === pages.length;
const say = [];
say.push('# Web platform tests in the browser', `revision: ${execFileSync('git', ['rev-parse', 'HEAD'], { encoding: 'utf8' }).trim()}`, `wpt: ${revision}`, `chrome: ${version}`,
  `run: ${env.GITHUB_SERVER_URL}/${env.GITHUB_REPOSITORY}/actions/runs/${env.GITHUB_RUN_ID} attempt ${env.GITHUB_RUN_ATTEMPT}`, '');
// The line by which testing/ci/results_site.mjs knows a run that came to its end.
say.push(whole ? `  ${sum.have}/${sum.want} of what Chrome passes, in ${pages.length} pages` : `no total: ${files.length - closings.length} of ${files.length} parts did not end, ${pages.length} pages were run`, '');
say.push('| how a page ended | pages |', '|---|---|', ...Object.entries(ends).sort((a, b) => b[1] - a[1]).map(([end, n]) => `| ${end} | ${n} |`), '');
say.push(`Not run: ${Object.entries(closings[0]?.left ?? {}).map(([kind, n]) => `${n} of the kind ${kind}`).join(', ')}. Pages of which wpt.fyi has nothing of Chrome's: ${sum.unknown}.`, '');
say.push('## Crashes', '', '| what | pages | one of them |', '|---|---|---|',
  ...[...crashes].sort((a, b) => b[1].length - a[1].length).slice(0, 60).map(([why, of]) => `| ${text(why)} | ${of.length} | ${text(of[0])} |`), '');
if (large.length) say.push('## Pages that left the machine little memory', '', ...large.map((page) => `- ${text(page.test)}: ${text(page.why)}`), '');
say.push('## By area, the most missing first', '', '| area | pages | we pass | Chrome passes | share |', '|---|---|---|---|---|',
  ...[...areas].sort(([, a], [, b]) => (b.want - b.have) - (a.want - a.have)).map(([name, a]) => `| ${text(name)} | ${a.pages} | ${a.have} | ${a.want} | ${share(a.have, a.want)} |`));
console.log(say.join('\n'));
