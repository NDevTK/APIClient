/* The nightly releases: the browser for each system as one file, which .github/workflows/packages.yml writes, and which the project's page
 * (testing/ci/results_site.mjs) names, the one place that sends a person to them, by an address that leads to the newest. The repository's releases are immutable: none is
 * changed once it is there, so each night has one of its own, whole from the start.
 *
 *   node testing/ci/release.mjs ask <sha>             `run=false` where the newest has a package of the programs of <sha>, else `run=true`
 *   node testing/ci/release.mjs tag <sha>             `tag=` with the tag that its release is to have, which is there from then on
 *   node testing/ci/release.mjs publish <sha> <tag> <dir>   makes a release of the packages of <dir>
 *
 * A package is there only once it opened a page on its own system. In the place of one that did not goes the last that did, so builds.json, a
 * file of the release beside them, says of each what revision it is. */
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { copyFileSync, mkdtempSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';

export const SYSTEMS = { 'linux-x64': 'Linux (x64)', 'windows-x64': 'Windows 10 and 11 (x64)', 'macos-arm64': 'macOS (Apple silicon)' };
const KEPT = 14, REPO = process.env.GITHUB_REPOSITORY || 'NDevTK/APIClient', PAGE = 'https://ndevtk.github.io/APIClient/';
export const address = (file) => `https://github.com/${REPO}/releases/latest/download/${file}`;
const gh = (...args) => execFileSync('gh', args, { encoding: 'utf8', maxBuffer: 1 << 26, stdio: ['ignore', 'pipe', 'inherit'] });
/* Those of the nights that have packages, the newest first. */
const releases = () => JSON.parse(gh('api', `repos/${REPO}/releases?per_page=100`)).filter((of) => /^nightly-\d/.test(of.tag_name) && !of.draft && of.assets.length)
  .sort((a, b) => b.published_at.localeCompare(a.published_at));

/* What the release has: of each system its file with its revision, time, size, digest and run. */
export function builds() {
  const asset = releases()[0]?.assets.find((of) => of.name === 'builds.json');
  return asset ? JSON.parse(gh('api', '-H', 'Accept: application/octet-stream', `repos/${REPO}/releases/assets/${asset.id}`)) : {};
}

/* Whether main has a revision from before another: two runs end in any order, and a person is not to have the older of the two. */
const isBefore = (one, other) => one !== other && JSON.parse(gh('api', `repos/${REPO}/compare/${other}...${one}`)).status === 'behind';

/* Whether the programs of two revisions are made of the same files. */
const isSame = (one, other) => {
  try { execFileSync('git', ['diff', '--quiet', one, other, '--', ':!docs', ':!testing', ':!tools', ':!.github', ':!*.md'], { stdio: 'ignore' }); return true; } catch { return false; }
};

const said = (all) => `Built each night from \`main\`, and opened on its own system before it is put here. Early software: use it for sites you may test.

| System | File | Revision | Built | SHA-256 |
|---|---|---|---|---|
${Object.entries(all).map(([system, of]) => `| ${SYSTEMS[system]} | ${of.file} | ${of.revision.slice(0, 9)} | ${of.at.slice(0, 10)} | \`${of.sha256}\` |`).join('\n')}

[Download](${PAGE}) and [how to start it](https://github.com/${REPO}#running-a-downloaded-build)
`;

/* No tag of an immutable release is had twice, a deleted one's neither. */
function tag(sha) {
  const own = `nightly-${new Date().toISOString().slice(0, 10)}-${process.env.GITHUB_RUN_NUMBER}.${process.env.GITHUB_RUN_ATTEMPT}`;
  gh('api', '-X', 'POST', `repos/${REPO}/git/refs`, '-f', `ref=refs/tags/${own}`, '-f', `sha=${sha}`);
  return own;
}

/* Those whose run ended without a release: of the day before yesterday and earlier, as a run that began before midnight has its tag yet. */
function forgets() {
  const day = new Date(Date.now() - 24 * 60 * 60 * 1000).toISOString().slice(0, 10);
  const have = new Set(JSON.parse(gh('api', `repos/${REPO}/releases?per_page=100`)).map((of) => of.tag_name));
  const tags = JSON.parse(gh('api', `repos/${REPO}/git/matching-refs/tags/nightly-`)).map((of) => of.ref.slice('refs/tags/'.length));
  for (const old of tags.filter((of) => /^nightly-\d{4}-\d\d-\d\d-/.test(of) && of.slice(8, 18) < day && !have.has(of))) gh('api', '-X', 'DELETE', `repos/${REPO}/git/refs/tags/${old}`);
}

function publish(sha, tag, dir) {
  const all = builds(), last = releases(), files = [], out = mkdtempSync(join(tmpdir(), 'release-'));
  for (const [system] of Object.entries(SYSTEMS)) {
    const file = readdirSync(dir).find((name) => name.startsWith(`apiclient-${system}.`)), isLate = file && all[system] && isBefore(sha, all[system].revision);
    if (!file || isLate) {
      console.log(`${system}: ${isLate ? 'a newer one is there' : 'no package that opened'}${all[system] ? `, so that of ${all[system].revision} stays` : ''}`);
      if (all[system]) gh('release', 'download', last[0].tag_name, '-R', REPO, '--dir', out, '--pattern', all[system].file);
      continue;
    }
    const bytes = readFileSync(join(dir, file));
    all[system] = { file, revision: sha, at: new Date().toISOString(), size: bytes.length, sha256: createHash('sha256').update(bytes).digest('hex'),
      run: `https://github.com/${REPO}/actions/runs/${process.env.GITHUB_RUN_ID}` };
    copyFileSync(join(dir, file), join(out, file));
    files.push(file);
  }
  if (!files.length && Object.values(all).some((of) => isBefore(sha, of.revision))) return console.log('newer ones are there: no release is made');
  if (!files.length) { console.error('no package to put there'); process.exit(1); }
  const notes = join(tmpdir(), 'notes.md'), day = new Date().toISOString().slice(0, 10);
  writeFileSync(join(out, 'builds.json'), JSON.stringify(all, null, 1)); writeFileSync(notes, said(all));
  gh('release', 'create', tag, '-R', REPO, '--verify-tag', '--title', `Nightly build of ${day}`, '--notes-file', notes, '--latest',
    ...readdirSync(out).map((name) => join(out, name)));
  console.log(`${tag}: ${files.length} package(s) of ${sha}`);
  for (const old of last.slice(KEPT - 1)) gh('release', 'delete', old.tag_name, '-R', REPO, '--yes');
  forgets();
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? '').href) {
  const [act, sha, ...more] = process.argv.slice(2);
  if (act === 'ask' && sha) {
    console.log(`run=${!Object.values(builds()).some((of) => isSame(of.revision, sha))}`);
  } else if (act === 'tag' && sha) console.log(`tag=${tag(sha)}`);
  else if (act === 'publish' && sha && more.length === 2) publish(sha, ...more);
  else { console.error('usage: node testing/ci/release.mjs ask <sha> | tag <sha> | publish <sha> <tag> <dir>'); process.exit(2); }
}
