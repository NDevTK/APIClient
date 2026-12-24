/* Builds the browser's three programs, the host, its network process and its renderer process, and the drivers its tests start.
 *
 *   node tools/host_build.mjs [dev]              builds them into out/, for release or with debug assertions armed (`dev`)
 *   node tools/host_build.mjs --revision [renderer]   prints the source revision of the host's programs, or of the renderer's
 *
 * Each program states the revision it was compiled from on `--version`: host/build_revision.rs makes APICLIENT_REVISION part of
 * every member's fingerprint. A target directory (CARGO_TARGET_DIR, or each workspace's own) belongs to one checkout at a time. */
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { copyFileSync, existsSync, lstatSync, mkdirSync, readFileSync, readlinkSync } from "node:fs";
import { dirname, join, resolve, sep } from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = resolve(import.meta.dirname, "..");
const run = (cmd, args, opts) => spawnSync(cmd, args, { encoding: "utf8", maxBuffer: 1 << 28, ...opts });
/* An executable's file name on this OS. */
const exe = (name) => (process.platform === "win32" ? name + ".exe" : name);
/* Where the programs and the drivers of the tests are put. */
export const OUT = join(ROOT, "out");

/* The directories a compile of the host's programs reads, and those one of the renderer process reads. */
const HOST_SCOPE = ["host", "messages", "cookies", "url", "unicode", "sha", "tools/followed_chromium.json"];
const RENDERER_SCOPE = ["renderer_process", "renderer", "messages", "cookies", "url", "unicode", "sha", "math", "raster", "fonts", "host/images",
                        "host/sandbox", "host/check", "testing/findings"];

/* The checkout at `root`'s source revision, lower-case hex: a digest of its commit's trees at `scope` and
   of every path there `git status` reports changed or untracked (not ignored), with its content as it is now.
   Two checkouts whose sources are the same answer the same revision, whichever commit or directory holds them.
   A member's include of a file outside the scope is refused, since the revision would not cover it. */
export function sourceRevision(root, scope = HOST_SCOPE) {
  const git = (args) => {
    const r = run("git", ["-C", root, ...args]);
    if (r.status !== 0) throw new Error("[host-build] git " + args.join(" ") + " failed in " + root + ": " + r.stderr);
    return r.stdout;
  };
  const h = createHash("sha256");
  for (const d of scope) h.update("tree " + d + " " + git(["rev-parse", "HEAD:" + d]).trim() + "\n");
  /* --porcelain=v1 -z: `XY path`, and a rename's or copy's source path as the next field. */
  const fields = git(["status", "--porcelain=v1", "-z", "--untracked-files=all", "--", ...scope]).split("\0");
  const paths = [];
  for (let i = 0; i < fields.length; i++) {
    if (fields[i] === "") continue;
    paths.push(fields[i].slice(3));
    if (fields[i][0] === "R" || fields[i][0] === "C") paths.push(fields[++i]);
  }
  for (const p of [...new Set(paths)].sort()) {
    let what;
    try {
      const st = lstatSync(join(root, p));
      what = st.isSymbolicLink() ? "link " + readlinkSync(join(root, p))
           : "file " + createHash("sha256").update(readFileSync(join(root, p))).digest("hex");
    } catch (e) {
      if (e.code !== "ENOENT") throw e;
      what = "absent";
    }
    h.update(p + "\0" + what + "\n");
  }
  const inScope = (abs) => scope.some((d) => abs === join(root, d) || abs.startsWith(join(root, d) + sep));
  for (const rs of git(["ls-files", "-co", "--exclude-standard", "--", ...scope.filter((d) => existsSync(join(root, d, "Cargo.toml"))).map((d) => d + "/*.rs")]).split("\n").filter(Boolean)) {
    const text = existsSync(join(root, rs)) ? readFileSync(join(root, rs), "utf8") : "";
    for (const m of text.matchAll(/\binclude(?:_str|_bytes)?!\(\s*"([^"]+)"/g)) {
      const at = resolve(dirname(join(root, rs)), m[1]);
      if (!inScope(at))
        throw new Error("[host-build] " + rs + " includes " + m[1] + ", outside the source revision's scope " +
                        scope.join(", ") + "; widen that scope to it");
    }
  }
  return h.digest("hex");
}

/* The target directory of a workspace. */
const targetOf = (workspace) => process.env.CARGO_TARGET_DIR || join(ROOT, workspace, "target");

/* `cargo build <args>` in `workspace` with the revision `scope` has, then [from below the target, name in `to`] each copied. */
function build(workspace, scope, args, copies, to = OUT, env = {}) {
  const revision = sourceRevision(ROOT, scope);
  console.error(`[host-build] ${workspace}: cargo build ${args.join(" ")}`);
  const c = run("cargo", ["build", ...args], { cwd: join(ROOT, workspace), stdio: ["ignore", "inherit", "inherit"],
                                               env: { ...process.env, ...env, APICLIENT_REVISION: revision } });
  if (c.error || c.status !== 0) throw new Error(`[host-build] cargo build in ${workspace} ended ${c.error?.message ?? c.status}`);
  mkdirSync(to, { recursive: true });
  return copies.map(([from, name]) => {
    copyFileSync(join(targetOf(workspace), from), join(to, name));
    return [join(to, name), revision];
  });
}

/* A driver of the tests, the example or the binary `name` of the host's package `pkg`, built with debug assertions armed. `env`
   adds what the package's build script reads (host/net's names the network stack). Each answers the driver's path. */
export const hostExample = (pkg, name, env) =>
  build("host", HOST_SCOPE, ["--locked", "--profile", "host-dev", "-p", pkg, "--example", name],
        [[join("host-dev", "examples", exe(name)), exe(name)]], join(OUT, "drivers"), env)[0][0];
export const hostBin = (pkg, name, env) =>
  build("host", HOST_SCOPE, ["--locked", "--profile", "host-dev", "-p", pkg, "--bin", name],
        [[join("host-dev", exe(name)), exe(name)]], join(OUT, "drivers"), env)[0][0];

/* The three programs, each checked to state the revision it was built from. */
export function buildPrograms(dev) {
  const [profile, renderer] = dev ? ["host-dev", "debug"] : ["release", "release"];
  const programs = [
    ...build("host", HOST_SCOPE, ["--locked", "--profile", profile, "-p", "apiclient-host", "-p", "apiclient-net-process"],
             ["apiclient-host", "apiclient-net-process"].map((name) => [join(profile, exe(name)), exe(name)])),
    ...build("renderer_process", RENDERER_SCOPE, ["--locked", ...(dev ? [] : ["--release"])],
             [[join(renderer, exe("apiclient-renderer-process")), exe("apiclient-renderer-process")]]),
  ];
  for (const [path, revision] of programs) {
    const said = run(path, ["--version"]).stdout?.trim(), name = path.split(sep).pop().replace(/\.exe$/, "");
    if (said !== `${name} ${revision}`) throw new Error(`[host-build] ${path} answers --version with ${said}, not ${name} ${revision}`);
  }
  return programs.map(([path]) => path);
}

/* The host's `--additional-trust-anchors` for a run that reaches real servers: the PEM file APICLIENT_CA_BUNDLE names, such as a
   TLS-intercepting proxy's CA, as Chrome's enterprise policy adds one; none when it is unset, the verifier then trusting the Chrome
   Root Store alone. */
export const trustAnchorArgs = () =>
  process.env.APICLIENT_CA_BUNDLE ? ["--additional-trust-anchors", process.env.APICLIENT_CA_BUNDLE] : [];

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const [what, of] = process.argv.slice(2);
  if (what === "--revision" && (of === undefined || of === "renderer")) console.log(sourceRevision(ROOT, of ? RENDERER_SCOPE : HOST_SCOPE));
  else if (what === undefined || (what === "dev" && of === undefined)) for (const path of buildPrograms(what === "dev")) console.log(path);
  else {
    console.error("usage: node tools/host_build.mjs [dev | --revision [renderer]]");
    process.exit(2);
  }
}
