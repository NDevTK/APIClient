/* Opens real sites on a GitHub machine of its own (.github/workflows/sites.yml) and brings back what testing/sites.mjs wrote.
 *
 *   node tools/sites_run.mjs <rev> <dir> <name>=<address>...
 *
 * The key is made for this one run and never leaves <dir>; the run encrypts to its certificate. The run takes the release programs
 * of <rev>, which tools/ghtest.mjs has built. It waits, and leaves sites.md, each site's log and result in <dir>. */
import { execFileSync, spawnSync } from 'node:child_process';
import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

const die = (m) => { console.error(`[sites_run] ${m}`); process.exit(1); };
const [rev, dir, ...sites] = process.argv.slice(2);
if (!rev || !dir || !sites.length || !sites.every((s) => /^[A-Za-z0-9-]+=https?:\/\/\S+$/.test(s))) die('usage: node tools/sites_run.mjs <rev> <dir> <name>=<address>...');
if (existsSync(dir)) die(`${dir} exists`);
const run = (command, args, options = {}) => execFileSync(command, args, { encoding: 'utf8', maxBuffer: 1 << 28, ...options });
const api = (path, ...more) => run('gh', ['api', `repos/{owner}/{repo}/actions/${path}`, ...more]);
const sha = run('git', ['rev-parse', '--verify', `${rev}^{commit}`]).trim();
mkdirSync(dir, { recursive: true, mode: 0o700 });
const key = join(dir, 'key.pem'), certificate = join(dir, 'to.pem');
run('openssl', ['req', '-x509', '-newkey', 'rsa:3072', '-nodes', '-keyout', key, '-out', certificate, '-days', '2', '-subj', '/CN=sites'], { stdio: ['ignore', 'pipe', 'ignore'] });
const der = execFileSync('openssl', ['x509', '-in', certificate, '-outform', 'DER']).toString('base64');
const known = new Set(JSON.parse(api('workflows/sites.yml/runs?per_page=30')).workflow_runs.map((r) => r.id));
api('workflows/sites.yml/dispatches', '-X', 'POST', '-f', 'ref=main', '-f', `inputs[ref]=${sha}`, '-f', `inputs[sites]=${sites.join(' ')}`, '-f', `inputs[certificate]=${der}`);
let mine = null;
for (;;) {
  spawnSync('sleep', ['15']);
  mine = mine ? JSON.parse(api(`runs/${mine.id}`)) : JSON.parse(api('workflows/sites.yml/runs?per_page=30')).workflow_runs.find((r) => !known.has(r.id) && r.display_title.includes(sha));
  if (mine?.status === 'completed') break;
}
if (mine.conclusion !== 'success') die(`the run ended ${mine.conclusion}: ${mine.html_url}`);
const [artifact] = JSON.parse(api(`runs/${mine.id}/artifacts`)).artifacts;
const zip = join(dir, 'sites.zip'), cms = join(dir, 'sites.cms'), tgz = join(dir, 'out.tgz');
writeFileSync(zip, execFileSync('gh', ['api', `repos/{owner}/{repo}/actions/artifacts/${artifact.id}/zip`], { maxBuffer: 1 << 28 }));
run('python3', ['-I', '-m', 'zipfile', '-e', zip, dir]);
run('openssl', ['cms', '-decrypt', '-inform', 'DER', '-in', cms, '-inkey', key, '-recip', certificate, '-out', tgz]);
run('tar', ['-C', dir, '-xzf', tgz]);
for (const f of [zip, cms, tgz, key]) rmSync(f);
console.log(readFileSync(join(dir, 'said.txt'), 'utf8'));
