/* Which revision of the web platform tests runs: the last on which wpt.fyi has a whole run of the followed Chrome (or, where it has none
 * yet, of the stable one), so that each page's result stands beside Chrome's.
 *
 *   node testing/wpt/chrome_run.mjs <chrome.json>     writes Chrome's results there, and `wpt=<revision>` and `chrome=<version>` to stdout */
import { readFileSync, writeFileSync } from 'node:fs';
import { gunzipSync } from 'node:zlib';

const out = process.argv[2];
if (!out) { console.error('usage: node testing/wpt/chrome_run.mjs <chrome.json>'); process.exit(2); }
const followed = JSON.parse(readFileSync(new URL('../../tools/followed_chromium.json', import.meta.url), 'utf8')).fullVersion;
const get = async (url) => { const r = await fetch(url); if (!r.ok) throw new Error(`${url} answered ${r.status}`); return r; };
const runs = async (product) => (await get(`https://wpt.fyi/api/runs?product=${product}&label=stable&label=master&max-count=1`)).json();
const [run] = [...await runs(`chrome-${followed}`).catch(() => []), ...await runs('chrome')];
if (!run) throw new Error('wpt.fyi has no run of a stable Chrome');
const bytes = Buffer.from(await (await get(run.results_url)).arrayBuffer());
writeFileSync(out, bytes[0] === 0x1f ? gunzipSync(bytes) : bytes);
console.log(`wpt=${run.full_revision_hash}\nchrome=${run.browser_version}`);
