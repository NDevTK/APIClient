/* Starts a run on GitHub's runners for a lane's revision.
 *
 *   node tools/ghtest.mjs <rev> --lane <name>              the release programs (programs.yml), which tools/getbuild.mjs fetches
 *   node tools/ghtest.mjs <rev> --lane <name> --sandbox    the sandbox's checks on Linux, Windows and macOS (host-matrix.yml)
 *
 * The runners are GitHub's, shared and free, so the load is held small by the owner's rule: at most five runs at once, one for a
 * lane, and none that would wait for a machine. Where the rule leaves no room this refuses and names what is active: go on with
 * other work and ask again later. The revision goes to claude/lane-<name>, whose tip only moves forward: a <rev> that does not
 * descend from it gets a commit with <rev>'s tree and both as parents, and <rev> itself is what is run. */
import { execFileSync, spawnSync } from "node:child_process";

const die = (...m) => { console.error("[ghtest] " + m.join("\n[ghtest] ")); process.exit(2); };
const git = (...a) => execFileSync("git", a, { encoding: "utf8" }).trim();
const ok = (...a) => spawnSync("git", a, { stdio: "ignore" }).status === 0;

const LIMIT = 5, WORKFLOWS = ["programs", "test262", "host-matrix", "renderer", "host", "heap"];
const args = process.argv.slice(2), at_lane = args.indexOf("--lane");
const lane = at_lane < 0 ? "" : args.splice(at_lane, 2)[1] || "";
const sandbox = args.includes("--sandbox"), [rev, ...rest] = args.filter((a) => a !== "--sandbox");
if (!rev || rest.length || !/^[a-z][a-z0-9]{1,20}$/.test(lane)) die("usage: node tools/ghtest.mjs <rev> --lane <name> [--sandbox]");
const sha = git("rev-parse", "--verify", `${rev}^{commit}`);
const listed = spawnSync("gh", ["api", "repos/{owner}/{repo}/actions/runs?per_page=100", "--jq",
                                `.workflow_runs[]|select(.status!="completed" and (.path|IN(${WORKFLOWS.map((w) => `".github/workflows/${w}.yml"`).join(",")})))|.display_title`],
                         { encoding: "utf8" });
if (listed.status !== 0) die(`the active runs were not read: ${(listed.stderr || String(listed.error)).trim()}`);
const active = listed.stdout.split("\n").filter(Boolean);
if (active.length >= LIMIT || active.some((t) => t.split(" ")[1] === lane))
  die(`no run was started: ${active.length} of ${LIMIT} are active${active.length < LIMIT ? `, ${lane}'s among them` : ""}:`, ...active);

const branch = `claude/lane-${lane}`, ref = `refs/heads/${branch}`;
const remoteTip = () => git("ls-remote", "origin", ref).split(/\s+/)[0];
git("fetch", "-q", "origin", "main");
if (!ok("merge-base", "origin/main", sha)) die(`${sha.slice(0, 9)} shares no history with origin/main`);
const old = remoteTip();
let send = sha;
if (old) git("fetch", "-q", "origin", ref);
if (old && !ok("merge-base", "--is-ancestor", old, sha))
  send = ok("merge-base", "--is-ancestor", sha, old) ? old
    : git("commit-tree", `${sha}^{tree}`, "-p", old, "-p", sha, "-m", `lane ${lane}: now at ${sha}`);
if (send !== old) {
  /* tools/githooks/pre-push counts the same range: from the branch's tip, or from main for a new branch. */
  const n = git("rev-list", "--count", `${old || git("rev-parse", "origin/main")}..${send}`);
  const r = spawnSync("git", ["push", "-q", "origin", `${send}:${ref}`],
                      { stdio: "inherit", env: { ...process.env, APICLIENT_PUBGATE: `${send}:${n}` } });
  if (r.status !== 0 || remoteTip() !== send) die(`the push of ${send.slice(0, 9)} to ${branch} did not land`);
}
/* host-matrix.yml is run as the lane's branch holds it, so a change to its steps is what the run reads. */
const [workflow, at, inputs] = sandbox ? ["host-matrix", branch, { ref: sha, lane, part: "sandbox" }] : ["programs", "main", { ref: sha, lane }];
const r = spawnSync("gh", ["api", "-X", "POST", `repos/{owner}/{repo}/actions/workflows/${workflow}.yml/dispatches`, "-f", `ref=${at}`,
                           ...Object.entries(inputs).flatMap(([k, v]) => ["-f", `inputs[${k}]=${v}`])], { stdio: "inherit" });
if (r.status !== 0) die("the run was not started");
console.log(`[ghtest] started ${workflow}: ${JSON.stringify(inputs)}`);
