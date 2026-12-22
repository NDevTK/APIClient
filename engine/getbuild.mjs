/* Fetches programs GitHub's runners built (.github/workflows/build.yml), instead of compiling them here.
 *
 *   node engine/getbuild.mjs <rev> <native|dev-host|release-host> <dir>
 *
 * <rev> is on GitHub already: a lane's branch (engine/lanepush.mjs, whose --build starts the run) or a published one.
 * It waits for the build, and prints the directory <dir>/<program>-<sha8>, which holds the program. A release host's
 * directory is the artifacts directory testing/census/census.mjs run takes. A build that failed exits nonzero with the
 * address of its log. */
import { execFileSync, spawnSync } from "node:child_process";
import { chmodSync, existsSync, mkdirSync, openSync, closeSync, readdirSync, readFileSync, renameSync, rmSync } from "node:fs";
import { join, resolve } from "node:path";

const die = (m) => { console.error(`[getbuild] ${m}`); process.exit(1); };
const [rev, program, dir] = process.argv.slice(2);
if (!rev || !["native", "dev-host", "release-host"].includes(program) || !dir)
  die("usage: node engine/getbuild.mjs <rev> <native|dev-host|release-host> <dir>");
const sha = execFileSync("git", ["rev-parse", "--verify", `${rev}^{commit}`], { encoding: "utf8" }).trim();
const out = join(resolve(dir), `${program}-${sha.slice(0, 8)}`);
const at = () => (existsSync(join(out, "REVISION")) ? readFileSync(join(out, "REVISION"), "utf8").trim() : null);
if (at() === sha) { console.log(out); process.exit(0); }
if (existsSync(out)) die(`${out} exists and does not hold ${program} of ${sha}`);

const api = (path) => {
  const r = spawnSync("gh", ["api", `repos/{owner}/{repo}/actions/${path}`], { encoding: "utf8" });
  return r.status === 0 ? JSON.parse(r.stdout) : null;
};
const LIMIT_S = 60 * 60;
let id = null;
for (let s = 0; id === null; s += 15) {
  const found = api(`artifacts?name=${program}-${sha}&per_page=1`);
  if (found && found.artifacts.length && !found.artifacts[0].expired) { id = found.artifacts[0].id; break; }
  const runs = api("workflows/build.yml/runs?per_page=50");
  if (runs && found) {
    const mine = runs.workflow_runs.filter((r) => r.display_title.split(" ")[0] === "build" &&
                                                  r.display_title.split(" ").includes(sha) && r.display_title.split(" ").includes(program));
    if (!mine.length) die(`no build of ${program} at ${sha} was started: node engine/lanepush.mjs <rev> --lane <name> --build ${program}`);
    if (mine.every((r) => r.status === "completed"))
      if (mine[0].conclusion !== "success") die(`the build ended ${mine[0].conclusion}: ${mine[0].html_url}`);
  }
  if (s >= LIMIT_S) die(`no ${program} of ${sha} after ${LIMIT_S / 60} minutes of waiting`);
  spawnSync("sleep", ["15"]);
}
const tmp = `${out}.part`, zip = `${out}.zip`;
rmSync(tmp, { recursive: true, force: true });
mkdirSync(tmp, { recursive: true });
const fd = openSync(zip, "w");
const r = spawnSync("gh", ["api", `repos/{owner}/{repo}/actions/artifacts/${id}/zip`], { stdio: ["ignore", fd, "inherit"] });
closeSync(fd);
if (r.status !== 0 || spawnSync("python3", ["-I", "-m", "zipfile", "-e", zip, tmp], { stdio: "inherit" }).status !== 0)
  die(`artifact ${id} was not fetched whole`);
rmSync(zip);
for (const f of readdirSync(tmp)) if (!/\.json$|^REVISION$/.test(f)) chmodSync(join(tmp, f), 0o755);
renameSync(tmp, out);
if (at() !== sha) die(`${out} names ${at()}, not ${sha}`);
console.log(out);
