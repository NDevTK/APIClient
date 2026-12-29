/* Builds the browser's three programs, the host, its network process and its renderer process, and the drivers its tests start.
 *
 *   node tools/host_build.mjs [dev]              builds them into out/, for release or with debug assertions armed (`dev`)
 *   node tools/host_build.mjs --revision   prints the source revision that the programs state on `--version`
 *
 * The three read it from APICLIENT_REVISION as they are compiled, and a build without it, as every test's is, states none. A target
 * directory (target/, or CARGO_TARGET_DIR) belongs to one checkout, since cargo judges by its files' times what to compile again. */
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { copyFileSync, existsSync, lstatSync, mkdirSync, readFileSync, readlinkSync } from "node:fs";
import { dirname, join, resolve, sep } from "node:path";
import { fileURLToPath } from "node:url";
import { crates } from "./crates.mjs";

const ROOT = resolve(import.meta.dirname, "..");
const run = (cmd, args, opts) => spawnSync(cmd, args, { encoding: "utf8", maxBuffer: 1 << 28, ...opts });
/* An executable's file name on this OS. */
const exe = (name) => (process.platform === "win32" ? name + ".exe" : name);
/* Where the programs and the drivers of the tests are put. */
export const OUT = join(ROOT, "out");

/* What a compile of the programs reads. */
const scopeOf = (root) => ["Cargo.toml", "Cargo.lock", "rust-toolchain.toml", ...crates(root), "testing/findings", "tools/followed_chromium.json"];

/* The checkout at `root`'s source revision, lower-case hex: a digest of its commit's trees at `scopeOf` and
   of every path there `git status` reports changed or untracked (not ignored), with its content as it is now.
   Two checkouts whose sources are the same answer the same revision, whichever commit or directory holds them.
   A member's include of a file outside the scope is refused, since the revision would not cover it. */
export function sourceRevision(root) {
  const scope = scopeOf(root);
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
  for (const rs of git(["ls-files", "-co", "--exclude-standard", "--", ...scope.map((d) => d + "/*.rs")]).split("\n").filter(Boolean)) {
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

const TARGET = process.env.CARGO_TARGET_DIR || join(ROOT, "target");

/* `cargo build <args>`, then [from below the target, name in `to`] each copied, and the revision they were built from. */
function build(args, copies, to = OUT, env = {}) {
  const revision = sourceRevision(ROOT);
  console.error(`[host-build] cargo build ${args.join(" ")}`);
  const c = run("cargo", ["build", "--locked", ...args], { cwd: ROOT, stdio: ["ignore", "inherit", "inherit"],
                                                           env: { ...process.env, ...env, APICLIENT_REVISION: revision } });
  if (c.error || c.status !== 0) throw new Error(`[host-build] cargo build ended ${c.error?.message ?? c.status}`);
  mkdirSync(to, { recursive: true });
  const paths = copies.map(([from, name]) => {
    copyFileSync(join(TARGET, from), join(to, name));
    return join(to, name);
  });
  return { paths, revision };
}

/* Whether something was built here with debug assertions, so that a driver takes no build of all that it stands on. */
export const hasBuild = () => existsSync(join(TARGET, "debug"));

/* A driver of the tests, the example or the binary `name` of the host's package `pkg`, built with debug assertions armed. `env`
   adds what the package's build script reads. Each answers the driver's path. */
export const hostExample = (pkg, name, env) =>
  build(["-p", pkg, "--example", name], [[join("debug", "examples", exe(name)), exe(name)]], join(OUT, "drivers"), env).paths[0];
export const hostBin = (pkg, name, env) =>
  build(["-p", pkg, "--bin", name], [[join("debug", exe(name)), exe(name)]], join(OUT, "drivers"), env).paths[0];

/* The three programs, each checked to state the revision it was built from. */
export function buildPrograms(dev) {
  const names = ["apiclient-host", "apiclient-net-process", "apiclient-renderer-process"];
  const { paths, revision } = build([...(dev ? [] : ["--release"]), ...names.flatMap((name) => ["-p", name])],
                                    names.map((name) => [join(dev ? "debug" : "release", exe(name)), exe(name)]));
  for (const [i, name] of names.entries()) {
    const said = run(paths[i], ["--version"]).stdout?.trim();
    if (said !== `${name} ${revision}`) throw new Error(`[host-build] ${paths[i]} answers --version with ${said}, not ${name} ${revision}`);
  }
  return paths;
}

/* The host's `--additional-trust-anchors` for a run that reaches real servers: the PEM file APICLIENT_CA_BUNDLE names, such as a
   TLS-intercepting proxy's CA, as Chrome's enterprise policy adds one; none when it is unset, the verifier then trusting the Chrome
   Root Store alone. */
export const trustAnchorArgs = () =>
  process.env.APICLIENT_CA_BUNDLE ? ["--additional-trust-anchors", process.env.APICLIENT_CA_BUNDLE] : [];

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const [what, more] = process.argv.slice(2);
  if (what === "--revision" && more === undefined) console.log(sourceRevision(ROOT));
  else if (what === undefined || (what === "dev" && more === undefined)) for (const path of buildPrograms(what === "dev")) console.log(path);
  else {
    console.error("usage: node tools/host_build.mjs [dev | --revision]");
    process.exit(2);
  }
}
