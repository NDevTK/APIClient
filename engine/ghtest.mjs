/* Starts a test run on GitHub's runners (.github/workflows/fixtures.yml).
 *
 *   node engine/ghtest.mjs <rev> --lane <name> --docs "a b@2000" [--replay "a b"] [--release]
 *   node engine/ghtest.mjs <rev> --lane <name> --sandbox            the sandbox's checks on Linux, Windows and macOS
 *   node engine/ghtest.mjs <rev> --lane coord                       a range about to land, the coordinator's
 *
 * The runners are GitHub's, shared and free, so the load is held small by the owner's rule: at most five runs at once,
 * one for a lane, and none that would wait for a machine. A lane's run names at most LANE_DOCS documents on 2 runners;
 * the landing run takes every document on 8, replays the ones the range changed and builds the release host. Where the
 * rule leaves no room this refuses and names what is active: go on with other work and ask again later.
 * --release builds the release host, for a real site or a person's proof.
 * The revision goes to claude/lane-<name>, whose tip only moves forward: a <rev> that does not descend from it gets a
 * commit with <rev>'s tree and both as parents, and <rev> itself is what is tested. The table is ci/<rev>/fixtures.md on
 * ci-results (sandbox-<system>.md for --sandbox), and engine/getbuild.mjs fetches the programs. */
import { execFileSync, spawnSync } from "node:child_process";
import { docTable } from "./fixturepick.mjs";

const die = (...m) => { console.error("[ghtest] " + m.join("\n[ghtest] ")); process.exit(2); };
const git = (...a) => execFileSync("git", a, { encoding: "utf8" }).trim();
const ok = (...a) => spawnSync("git", a, { stdio: "ignore" }).status === 0;

const LIMIT = 5, LANE_DOCS = 24;
const opt = { lane: null, docs: null, replay: null };
let rev = null, release = false, sandbox = false;
for (let a = process.argv.slice(2), i = 0; i < a.length; i++) {
  const name = a[i].replace(/^--/, "");
  if (a[i] === "--release") release = true;
  else if (a[i] === "--sandbox") sandbox = true;
  else if (a[i].startsWith("--") && name in opt && a[i + 1] !== undefined) opt[name] = a[++i];
  else if (!a[i].startsWith("--") && rev === null) rev = a[i];
  else die(`unknown or incomplete argument ${a[i]}`);
}
const landing = opt.lane === "coord" && opt.docs === null && !sandbox;
if (rev === null || !/^[a-z][a-z0-9]{1,20}$/.test(opt.lane || "") || (!landing && opt.docs === null && !release && !sandbox) ||
    (sandbox && (opt.docs !== null || release)))
  die('usage: node engine/ghtest.mjs <rev> --lane <name> (--docs "..." [--replay "..."] [--release] | --sandbox)');
const docs = landing ? "all" : (opt.docs || "").trim(), replay = landing ? "changed" : (opt.replay || "").trim();
const named = `${docs} ${replay}`.split(/\s+/).filter(Boolean);
if (!landing && (named.includes("all") || named.length > LANE_DOCS))
  die(`${named.length} documents: a lane's run names at most ${LANE_DOCS}, the ones its change reaches; the landing run reads every one`);

const sha = git("rev-parse", "--verify", `${rev}^{commit}`);
/* The documents <rev> holds: test_forced.c's TF_DOCS table. A name it does not hold aborts the program at once, which the
   run would count as one document's row. */
const table = execFileSync("git", ["show", `${sha}:engine/host/test_forced.c`], { encoding: "utf8", maxBuffer: 1 << 26 });
const held = new Set(docTable(table).map((d) => d.name));
const unknown = landing ? [] : named.filter((d) => !held.has(d.split("@")[0]));
if (unknown.length) die(`${sha.slice(0, 9)} holds no document named ${unknown.join(" ")}; names are separated by spaces`);
const listed = spawnSync("gh", ["api", "repos/{owner}/{repo}/actions/runs?per_page=100", "--jq",
                                `.workflow_runs[]|select(.status!="completed" and (.path|IN(${["fixtures", "test262", "host-matrix", "renderer", "host", "heap"].map((w) => `".github/workflows/${w}.yml"`).join(",")})))|.display_title`],
                         { encoding: "utf8" });
if (listed.status !== 0) die(`the active runs were not read: ${(listed.stderr || String(listed.error)).trim()}`);
const active = listed.stdout.split("\n").filter(Boolean);
if (active.length >= LIMIT || active.some((t) => t.split(" ")[1] === opt.lane))
  die(`no run was started: ${active.length} of ${LIMIT} are active${active.length < LIMIT ? `, ${opt.lane}'s among them` : ""}:`, ...active);

const branch = `claude/lane-${opt.lane}`, ref = `refs/heads/${branch}`;
const remoteTip = () => git("ls-remote", "origin", ref).split(/\s+/)[0];
git("fetch", "-q", "origin", "main");
if (!ok("merge-base", "origin/main", sha)) die(`${sha.slice(0, 9)} shares no history with origin/main`);
const old = remoteTip();
let send = sha;
if (old) git("fetch", "-q", "origin", ref);
if (old && !ok("merge-base", "--is-ancestor", old, sha))
  send = ok("merge-base", "--is-ancestor", sha, old) ? old
    : git("commit-tree", `${sha}^{tree}`, "-p", old, "-p", sha, "-m", `lane ${opt.lane}: now at ${sha}`);
if (send !== old) {
  /* tools/githooks/pre-push counts the same range: from the branch's tip, or from main for a new branch. */
  const n = git("rev-list", "--count", `${old || git("rev-parse", "origin/main")}..${send}`);
  const r = spawnSync("git", ["push", "-q", "origin", `${send}:${ref}`],
                      { stdio: "inherit", env: { ...process.env, APICLIENT_PUBGATE: `${send}:${n}` } });
  if (r.status !== 0 || remoteTip() !== send) die(`the push of ${send.slice(0, 9)} to ${branch} did not land`);
}
/* host-matrix.yml is run as the lane's branch holds it, so a change to its steps is what the run reads. */
const [workflow, at, inputs] = sandbox ? ["host-matrix", branch, { ref: sha, lane: opt.lane, part: "sandbox" }]
  : ["fixtures", "main", { ref: sha, lane: opt.lane, docs, replay, release: String(landing || release), machines: landing ? "8" : "2" }];
const r = spawnSync("gh", ["api", "-X", "POST", `repos/{owner}/{repo}/actions/workflows/${workflow}.yml/dispatches`, "-f", `ref=${at}`,
                           ...Object.entries(inputs).flatMap(([k, v]) => ["-f", `inputs[${k}]=${v}`])], { stdio: "inherit" });
if (r.status !== 0) die("the run was not started");
console.log(`[ghtest] started ${workflow}: ${JSON.stringify(inputs)}`);
