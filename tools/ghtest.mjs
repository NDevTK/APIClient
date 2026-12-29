/* Starts a run on GitHub's runners for a lane's revision.
 *
 *   node tools/ghtest.mjs <rev> --lane <name>              the release programs (programs.yml), which tools/getbuild.mjs fetches
 *   node tools/ghtest.mjs <rev> --lane <name> --chrome     the same, compared then with Chrome over the wire, in pages and in the window
 *   node tools/ghtest.mjs <rev> --lane <name> --tests      every test, clippy and the recursion census on Linux and Windows (tests.yml)
 *   node tools/ghtest.mjs <rev> --lane <name> --sandbox    the sandbox's checks on Linux, Windows and macOS (host-matrix.yml)
 *   node tools/ghtest.mjs <rev> --lane <name> --macos      a page that the programs open on macOS (macos.yml), which --tests starts too where main holds <rev>
 *
 * A run of the same kind that is at work on the same revision is not started again. The revision goes to claude/lane-<name>, whose
 * tip only moves forward: a <rev> that does not descend from it gets a commit with <rev>'s tree and both as parents, and <rev>
 * itself is what is run. */
import { execFileSync, spawnSync } from "node:child_process";

const die = (...m) => { console.error("[ghtest] " + m.join("\n[ghtest] ")); process.exit(2); };
const git = (...a) => execFileSync("git", a, { encoding: "utf8" }).trim();
const ok = (...a) => spawnSync("git", a, { stdio: "ignore" }).status === 0;

const args = process.argv.slice(2), at_lane = args.indexOf("--lane");
const lane = at_lane < 0 ? "" : args.splice(at_lane, 2)[1] || "";
const [rev, kind, ...rest] = args;
const workflow = { undefined: "programs", "--chrome": "programs", "--tests": "tests", "--sandbox": "host-matrix", "--macos": "macos" }[kind];
if (!rev || !workflow || rest.length || !/^[a-z][a-z0-9]{1,20}$/.test(lane)) die("usage: node tools/ghtest.mjs <rev> --lane <name> [--chrome | --tests | --sandbox | --macos]");
const sha = git("rev-parse", "--verify", `${rev}^{commit}`);
/* The runs of this revision that `are`, by a jq condition, each by its title. */
const runs = (of, are) => {
  const listed = spawnSync("gh", ["api", `repos/{owner}/{repo}/actions/workflows/${of}.yml/runs?per_page=50`, "--jq", `.workflow_runs[]|select(${are})|.display_title`], { encoding: "utf8" });
  if (listed.status !== 0) die(`the runs of ${of}.yml were not read: ${(listed.stderr || String(listed.error)).trim()}`);
  return listed.stdout.split("\n").filter((title) => title.split(" ").includes(sha));
};
const starts = (of, at, inputs) => {
  const fields = Object.entries(inputs).flatMap(([k, v]) => ["-f", `inputs[${k}]=${v}`]);
  const r = spawnSync("gh", ["api", "-X", "POST", `repos/{owner}/{repo}/actions/workflows/${of}.yml/dispatches`, "-f", `ref=${at}`, ...fields], { stdio: "inherit" });
  if (r.status !== 0) die(`the run of ${of}.yml was not started`);
  console.log(`[ghtest] started ${of}: ${JSON.stringify(inputs)}`);
};
git("fetch", "-q", "origin", "main");
/* A revision has one try for a Mac, whatever came of it: one that no Mac took was not run there, and the next revision has its own. */
const hadMac = () => runs("macos", "true").length > 0;
if (kind === "--tests" && ok("merge-base", "--is-ancestor", sha, "origin/main") && !hadMac()) starts("macos", "main", { ref: sha });
if (workflow === "macos" && hadMac()) { console.log(`[ghtest] ${sha.slice(0, 9)} had its try for a Mac`); process.exit(0); }
const same = runs(workflow, '.status!="completed"').find((title) => kind !== "--chrome" || title.endsWith(" beside Chrome"));
if (same) { console.log(`[ghtest] at work already: ${same}`); process.exit(0); }

const branch = `claude/lane-${lane}`, ref = `refs/heads/${branch}`;
const remoteTip = () => git("ls-remote", "origin", ref).split(/\s+/)[0];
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
/* host-matrix.yml is run as the lane's branch holds it, so a change to its steps is what the run reads, and so is another that the lane has changed.
 * The others are run as main holds them, whose kept build every lane finds. */
const changes = !ok("diff", "--quiet", `origin/main...${sha}`, "--", `.github/workflows/${workflow}.yml`);
const at = kind === "--sandbox" || changes ? branch : "main";
const inputs = { programs: { ref: sha, lane, beside_chrome: kind === "--chrome" }, tests: { ref: sha }, macos: { ref: sha }, "host-matrix": { ref: sha, lane, part: "sandbox" } }[workflow];
starts(workflow, at, inputs);
