/* The nightly release: the browser for each system as one file whose address never changes, which .github/workflows/packages.yml writes, and
 * which README.md and the results page (testing/ci/results_site.mjs) name.
 *
 *   node testing/ci/release.mjs ask <sha>             `run=false` where the release has all systems with the programs of <sha>, else `run=true`
 *   node testing/ci/release.mjs publish <sha> <dir>   puts the packages of <dir> in the place of those before them
 *
 * A package is there only once it opened a page on its own system. One that did not leaves the last that did, so builds.json, a file of the
 * release beside them, says of each what revision it is. */
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';

export const SYSTEMS = { 'linux-x64': 'Linux (x64)', 'windows-x64': 'Windows 10 and 11 (x64)', 'macos-arm64': 'macOS (Apple silicon)' };
const TAG = 'nightly', REPO = process.env.GITHUB_REPOSITORY || 'NDevTK/APIClient';
export const address = (file) => `https://github.com/${REPO}/releases/download/${TAG}/${file}`;
const gh = (...args) => execFileSync('gh', args, { encoding: 'utf8', maxBuffer: 1 << 26, stdio: ['ignore', 'pipe', 'inherit'] });
const releases = () => JSON.parse(gh('api', `repos/${REPO}/releases?per_page=100`));

/* What the release has: of each system its file with its revision, time, size, digest and run. */
export function builds() {
  const asset = releases().find((of) => of.tag_name === TAG)?.assets.find((of) => of.name === 'builds.json');
  return asset ? JSON.parse(gh('api', '-H', 'Accept: application/octet-stream', `repos/${REPO}/releases/assets/${asset.id}`)) : {};
}

/* Whether the programs of two revisions are made of the same files. */
const isSame = (one, other) => {
  try { execFileSync('git', ['diff', '--quiet', one, other, '--', ':!docs', ':!testing', ':!tools', ':!.github', ':!*.md'], { stdio: 'ignore' }); return true; } catch { return false; }
};

const said = (all) => `Built each night from \`main\`, and opened on its own system before it is put here. Early software: use it for sites you may test.

| System | File | Revision | Built | SHA-256 |
|---|---|---|---|---|
${Object.entries(all).map(([system, of]) => `| ${SYSTEMS[system]} | [${of.file}](${address(of.file)}) | ${of.revision.slice(0, 9)} | ${of.at.slice(0, 10)} | \`${of.sha256}\` |`).join('\n')}

[How to start it](https://github.com/${REPO}#running-a-downloaded-build)
`;

function publish(sha, dir) {
  const all = builds(), files = [];
  for (const [system] of Object.entries(SYSTEMS)) {
    const file = readdirSync(dir).find((name) => name.startsWith(`apiclient-${system}.`));
    if (!file) { console.log(`${system}: no package that opened, so the last one stays`); continue; }
    const bytes = readFileSync(join(dir, file));
    all[system] = { file, revision: sha, at: new Date().toISOString(), size: bytes.length, sha256: createHash('sha256').update(bytes).digest('hex'),
      run: `https://github.com/${REPO}/actions/runs/${process.env.GITHUB_RUN_ID}` };
    files.push(join(dir, file));
  }
  if (!files.length) { console.error('no package to put there'); process.exit(1); }
  const list = join(tmpdir(), 'builds.json'), notes = join(tmpdir(), 'notes.md');
  writeFileSync(list, JSON.stringify(all, null, 1)); writeFileSync(notes, said(all));
  if (!releases().some((of) => of.tag_name === TAG)) {
    gh('release', 'create', TAG, '-R', REPO, '--prerelease', '--target', sha, '--title', 'Nightly build', '--notes-file', notes);
  }
  gh('release', 'upload', TAG, '-R', REPO, '--clobber', ...files, list);
  gh('release', 'edit', TAG, '-R', REPO, '--notes-file', notes);
  gh('api', '-X', 'PATCH', `repos/${REPO}/git/refs/tags/${TAG}`, '-f', `sha=${sha}`, '-F', 'force=true');
  console.log(`${files.length} package(s) of ${sha}`);
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? '').href) {
  const [act, sha, dir] = process.argv.slice(2);
  if (act === 'ask' && sha) {
    const all = builds();
    console.log(`run=${!Object.keys(SYSTEMS).every((system) => all[system] && isSame(all[system].revision, sha))}`);
  } else if (act === 'publish' && sha && dir) publish(sha, dir);
  else { console.error('usage: node testing/ci/release.mjs ask <sha> | publish <sha> <dir>'); process.exit(2); }
}
