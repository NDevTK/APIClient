/* Puts a lane's unfinished work on its own branch, claude/lane-<name>, and asks GitHub's runners to test it.
 *
 *   node engine/lanepush.mjs <rev> --lane <name> [--docs "a b@2000" | --docs all] [--replay "a b"] [--wpt "areas"]
 *                           [--build "native dev-host release-host"]
 *
 * It moves that branch and no other: `main` and the session branch are engine/publish.mjs's. A lane rewrites its own
 * history, so where <rev> does not descend from the branch's tip the branch gets a commit that has <rev>'s tree and
 * both as parents. The branch only moves forward, nothing is forced, and <rev> itself is what the runners test.
 * `--docs all --replay changed` is the run before a range lands. Results are ci/<rev>/{fixtures,wpt}.md on
 * ci-results, and engine/getbuild.mjs fetches what --build names. With no list it only pushes. */
import { execFileSync, spawnSync } from "node:child_process";

const die = (...m) => { console.error("[lanepush] " + m.join("\n[lanepush] ")); process.exit(2); };
const git = (...a) => execFileSync("git", a, { encoding: "utf8" }).trim();
const ok = (...a) => spawnSync("git", a, { stdio: "ignore" }).status === 0;

const opt = { lane: null, docs: "", replay: "", wpt: null, build: "" };
let rev = null;
for (let a = process.argv.slice(2), i = 0; i < a.length; i++) {
  const name = a[i].replace(/^--/, "");
  if (a[i].startsWith("--") && name in opt && a[i + 1] !== undefined) opt[name] = a[++i];
  else if (!a[i].startsWith("--") && rev === null) rev = a[i];
  else die(`unknown or incomplete argument ${a[i]}`);
}
if (rev === null || !/^[a-z][a-z0-9]{1,20}$/.test(opt.lane || ""))
  die('usage: node engine/lanepush.mjs <rev> --lane <name> [--docs "..."] [--replay "..."] [--wpt "areas"] [--build "..."]');

const sha = git("rev-parse", "--verify", `${rev}^{commit}`);
const branch = `claude/lane-${opt.lane}`, ref = `refs/heads/${branch}`;
const remoteTip = () => git("ls-remote", "origin", ref).split(/\s+/)[0];
git("fetch", "-q", "origin", "main");
if (!ok("merge-base", "origin/main", sha)) die(`${sha.slice(0, 9)} shares no history with origin/main`);

const old = remoteTip();
let send = sha;
if (old) git("fetch", "-q", "origin", ref);
if (old && !ok("merge-base", "--is-ancestor", old, sha))
  send = ok("merge-base", "--is-ancestor", sha, old) && git("rev-parse", `${old}^{tree}`) === git("rev-parse", `${sha}^{tree}`)
    ? old : git("commit-tree", `${sha}^{tree}`, "-p", old, "-p", sha, "-m", `lane ${opt.lane}: now at ${sha}`);

if (send !== old) {
  /* engine/githooks/pre-push counts the same range: from the branch's tip, or from main for a new branch. */
  const n = git("rev-list", "--count", `${old || git("rev-parse", "origin/main")}..${send}`);
  const r = spawnSync("git", ["push", "-q", "origin", `${send}:${ref}`],
                      { stdio: "inherit", env: { ...process.env, APICLIENT_PUBGATE: `${send}:${n}` } });
  if (r.status !== 0 || remoteTip() !== send) die(`the push of ${send.slice(0, 9)} to ${branch} did not land`);
}
console.log(`[lanepush] ${branch} holds ${sha}`);

const run = (workflow, inputs) => {
  const r = spawnSync("gh", ["api", "-X", "POST", `repos/{owner}/{repo}/actions/workflows/${workflow}/dispatches`, "-f", "ref=main",
                             ...Object.entries({ ref: sha, ...(workflow === "wpt.yml" ? {} : { lane: opt.lane }), ...inputs }).flatMap(([k, v]) => ["-f", `inputs[${k}]=${v}`])],
                      { stdio: "inherit" });
  if (r.status !== 0) die(`${workflow} was not started`);
  console.log(`[lanepush] ${workflow} started for ${sha.slice(0, 9)}: ${JSON.stringify(inputs)}`);
};
if (opt.docs || opt.replay) run("fixtures.yml", { docs: opt.docs, replay: opt.replay });
if (opt.wpt !== null) run("wpt.yml", { areas: opt.wpt });
if (opt.build) run("build.yml", { programs: opt.build });
