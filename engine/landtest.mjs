/* Starts the one GitHub run a range gets before it lands: every fixture document, a replay of the ones the range
 * changed, and the release host for real sites (.github/workflows/fixtures.yml).
 *
 *   node engine/landtest.mjs <rev> [--docs "a b@2000"] [--replay "a b"]
 *
 * It is the coordinator's. Lanes test on this machine and start no run, by the owner's rule, and one landing run stands
 * at a time: while one is active this refuses and names it. --docs and --replay name documents for a small commit
 * added after a full run. The range goes to claude/lane-coord, whose tip only moves forward: a <rev> that does not
 * descend from it gets a commit with <rev>'s tree and both as parents, and <rev> itself is what is tested. The table is
 * ci/<rev>/fixtures.md on ci-results, and engine/getbuild.mjs fetches the programs. */
import { execFileSync, spawnSync } from "node:child_process";

const die = (...m) => { console.error("[landtest] " + m.join("\n[landtest] ")); process.exit(2); };
const git = (...a) => execFileSync("git", a, { encoding: "utf8" }).trim();
const ok = (...a) => spawnSync("git", a, { stdio: "ignore" }).status === 0;

const opt = { docs: "all", replay: "changed" };
let rev = null;
for (let a = process.argv.slice(2), i = 0; i < a.length; i++) {
  const name = a[i].replace(/^--/, "");
  if (a[i].startsWith("--") && name in opt && a[i + 1] !== undefined) opt[name] = a[++i];
  else if (!a[i].startsWith("--") && rev === null) rev = a[i];
  else die(`unknown or incomplete argument ${a[i]}`);
}
if (rev === null) die('usage: node engine/landtest.mjs <rev> [--docs "..."] [--replay "..."]');

const sha = git("rev-parse", "--verify", `${rev}^{commit}`);
const active = spawnSync("gh", ["api", "repos/{owner}/{repo}/actions/workflows/fixtures.yml/runs?per_page=20", "--jq",
                                '.workflow_runs[]|select(.status!="completed")|"\\(.html_url) \\(.display_title)"'], { encoding: "utf8" });
if (active.status !== 0) die(`the active runs were not read: ${(active.stderr || String(active.error)).trim()}`);
if (active.stdout.trim()) die("a landing run is active; wait for it or cancel it:", ...active.stdout.trim().split("\n"));

const branch = "claude/lane-coord", ref = `refs/heads/${branch}`;
const remoteTip = () => git("ls-remote", "origin", ref).split(/\s+/)[0];
git("fetch", "-q", "origin", "main");
if (!ok("merge-base", "origin/main", sha)) die(`${sha.slice(0, 9)} shares no history with origin/main`);
const old = remoteTip();
let send = sha;
if (old) git("fetch", "-q", "origin", ref);
if (old && !ok("merge-base", "--is-ancestor", old, sha))
  send = ok("merge-base", "--is-ancestor", sha, old) ? old
    : git("commit-tree", `${sha}^{tree}`, "-p", old, "-p", sha, "-m", `landing: now at ${sha}`);
if (send !== old) {
  /* engine/githooks/pre-push counts the same range: from the branch's tip, or from main for a new branch. */
  const n = git("rev-list", "--count", `${old || git("rev-parse", "origin/main")}..${send}`);
  const r = spawnSync("git", ["push", "-q", "origin", `${send}:${ref}`],
                      { stdio: "inherit", env: { ...process.env, APICLIENT_PUBGATE: `${send}:${n}` } });
  if (r.status !== 0 || remoteTip() !== send) die(`the push of ${send.slice(0, 9)} to ${branch} did not land`);
}
const r = spawnSync("gh", ["api", "-X", "POST", "repos/{owner}/{repo}/actions/workflows/fixtures.yml/dispatches", "-f", "ref=main",
                           "-f", `inputs[ref]=${sha}`, "-f", `inputs[docs]=${opt.docs}`, "-f", `inputs[replay]=${opt.replay}`],
                    { stdio: "inherit" });
if (r.status !== 0) die("the run was not started");
console.log(`[landtest] started for ${sha}: documents ${opt.docs}, replayed ${opt.replay}`);
