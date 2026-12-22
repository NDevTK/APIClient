/* Puts a lane's unfinished work on its own branch, claude/lane-<name>, and asks GitHub's runners to test it.
 *
 *   node engine/lanepush.mjs <rev> --lane <name> [--docs "a b@2000" | --docs all] [--replay "a b"] [--wpt "areas"]
 *                           [--build "native dev-host release-host"]
 *
 * It moves that branch and no other: `main` and the session branch are engine/publish.mjs's. A lane rewrites its own
 * history, so where <rev> does not descend from the branch's tip the branch gets a commit that has <rev>'s tree and
 * both as parents. The branch only moves forward, nothing is forced, and <rev> itself is what the runners test.
 * `--docs all --replay changed` is the run before a range lands. Results are ci/<rev>/{fixtures,wpt}.md on
 * ci-results, and engine/getbuild.mjs fetches what --build names. With no list it only pushes.
 * It starts a run when fewer than five are active in the repository and none is this lane's, and waits until then. */
import { execFileSync, spawnSync } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";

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

/* At most LIMIT runs at once in the repository, the daily ones apart: the owner's rule. Every lane is on this machine, so
   the count and the start stand under one lock, and a run is counted once GitHub lists it. A lane has one run at a time;
   the coordinator, which lands what the others wait for, has the rest. */
const LIMIT = 5, LANE_LIMIT = opt.lane === "coord" ? LIMIT : 1;
const LOCK = "/tmp/apiclient-actions.lock";
const pause = (s) => spawnSync("sleep", [String(s)]);
const active = () => {
  const r = spawnSync("gh", ["api", "repos/{owner}/{repo}/actions/runs?per_page=100", "--jq",
                             '.workflow_runs[]|select(.status!="completed" and .event!="schedule" and .event!="dynamic")|.display_title'],
                      { encoding: "utf8" });
  if (r.status !== 0) {
    console.error(`[lanepush] the active runs were not read, asking again: ${(r.stderr || String(r.error)).trim()}`);
    return null;
  }
  return r.stdout.split("\n").filter(Boolean);
};
const locked = (f) => {
  for (;;) {
    try { mkdirSync(LOCK); break; } catch (e) { if (e.code !== "EEXIST") throw e; }
    const holder = existsSync(`${LOCK}/pid`) ? Number(readFileSync(`${LOCK}/pid`, "utf8")) : 0;
    if (holder && !existsSync(`/proc/${holder}`)) rmSync(LOCK, { recursive: true, force: true });
    else pause(2);
  }
  writeFileSync(`${LOCK}/pid`, String(process.pid));
  try { return f(); } finally { rmSync(LOCK, { recursive: true, force: true }); }
};
const run = (workflow, inputs) => {
  let said = false;
  while (!locked(() => {
    const now = active();
    if (now === null) return false;
    if (now.length < LIMIT && now.filter((t) => t.split(" ")[1] === opt.lane).length < LANE_LIMIT) {
      start(workflow, inputs);
      for (let i = 0; i < 20; i++) { pause(2); const a = active(); if (a && a.length > now.length) break; }
      return true;
    }
    if (!said) console.log(`[lanepush] waiting to start ${workflow}: ${now.length} of ${LIMIT} runs are active:\n  ${now.join("\n  ")}`);
    said = true;
    return false;
  })) pause(20);
};
const start = (workflow, inputs) => {
  const r = spawnSync("gh", ["api", "-X", "POST", `repos/{owner}/{repo}/actions/workflows/${workflow}/dispatches`, "-f", "ref=main",
                             ...Object.entries({ ref: sha, lane: opt.lane, ...inputs }).flatMap(([k, v]) => ["-f", `inputs[${k}]=${v}`])],
                      { stdio: "inherit" });
  if (r.status !== 0) die(`${workflow} was not started`);
  console.log(`[lanepush] ${workflow} started for ${sha.slice(0, 9)}: ${JSON.stringify(inputs)}`);
};
if (opt.docs || opt.replay) run("fixtures.yml", { docs: opt.docs, replay: opt.replay });
if (opt.wpt !== null) run("wpt.yml", { areas: opt.wpt });
if (opt.build) run("build.yml", { programs: opt.build });
