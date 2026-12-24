/* The native host's build (`node engine/build.mjs native-host`): the host crate's lint, format check and
 * compile; and its run over a fixture document against the installed production ABI artifact, which
 * `node engine/stages.mjs native-host` makes.
 *
 * cargo's target directory caches the compiled dependencies (wasmtime takes minutes) beside the object store,
 * named by a hash of the toolchain alone (CARGO_TARGET_DIR overrides it), and is shared by every checkout:
 * cargo names each dependency's artifacts by its version, features and source, so two Cargo.lock files share
 * one target and a lock change rebuilds only the crates it moved. cargo judges a member fresh by modification times, so each build passes the checkout's
 * sourceRevision as APICLIENT_REVISION, which host/build_revision.rs makes part of every member's fingerprint;
 * lockedBuild holds one lock across a build and its copies, and the installed binaries state their revision.
 *
 *   node engine/native_host.mjs --revision    prints this checkout's source revision */

import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { copyFileSync, existsSync, lstatSync, mkdirSync, mkdtempSync, readFileSync, readlinkSync, renameSync, rmSync,
         writeFileSync }
  from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve, sep } from "node:path";
import { fileURLToPath } from "node:url";
import { documentRecord } from "./top_level_facts.mjs";

const run = (cmd, args, opts) => spawnSync(cmd, args, { encoding: "utf8", maxBuffer: 1 << 28, ...opts });

/* The workspace's target directory for the object store `store`, as the header states. */
export function cargoTarget(root, store) {
  const rustc = run("rustc", ["-vV"]);
  if (rustc.status !== 0) throw new Error("[native-host] rustc is not runnable: " + (rustc.stderr || rustc.error));
  const id = createHash("sha256").update(rustc.stdout).digest("hex").slice(0, 32);
  return process.env.CARGO_TARGET_DIR || join(dirname(store.dir), "cargo-host-" + id);
}

/* The directories a workspace member's compile reads: the workspace, and the engine sources its include_str!
   sites name (the C headers whose constants the zone's tests check against). */
const REVISION_SCOPE = ["host", "engine/host", "engine/followed_chromium.json"];

/* The checkout at `root`'s source revision, lower-case hex: a digest of its commit's trees at REVISION_SCOPE and
   of every path there `git status` reports changed or untracked (not ignored), with its content as it is now.
   Two checkouts whose sources are the same answer the same revision, whichever commit or directory holds them.
   A member's include of a file outside the scope is refused, since the revision would not cover it. */
export function sourceRevision(root) {
  const git = (args) => {
    const r = run("git", ["-C", root, ...args]);
    if (r.status !== 0) throw new Error("[native-host] git " + args.join(" ") + " failed in " + root + ": " + r.stderr);
    return r.stdout;
  };
  const h = createHash("sha256");
  for (const d of REVISION_SCOPE) h.update("tree " + d + " " + git(["rev-parse", "HEAD:" + d]).trim() + "\n");
  /* --porcelain=v1 -z: `XY path`, and a rename's or copy's source path as the next field. */
  const fields = git(["status", "--porcelain=v1", "-z", "--untracked-files=all", "--", ...REVISION_SCOPE]).split("\0");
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
  const inScope = (abs) => REVISION_SCOPE.some((d) => abs === join(root, d) || abs.startsWith(join(root, d) + sep));
  for (const rs of git(["ls-files", "-co", "--exclude-standard", "--", "host/*.rs"]).split("\n").filter(Boolean)) {
    const text = existsSync(join(root, rs)) ? readFileSync(join(root, rs), "utf8") : "";
    for (const m of text.matchAll(/\binclude(?:_str|_bytes)?!\(\s*"([^"]+)"/g)) {
      const at = resolve(dirname(join(root, rs)), m[1]);
      if (!inScope(at))
        throw new Error("[native-host] " + rs + " includes " + m[1] + ", outside the source revision's scope " +
                        REVISION_SCOPE.join(", ") + "; widen REVISION_SCOPE to it");
    }
  }
  return h.digest("hex");
}

/* Whether process `pid` exists (signal 0 delivers nothing; Node answers it on every OS). */
function alive(pid) {
  try { process.kill(pid, 0); return true; } catch (e) { return e.code === "EPERM"; }
}

/* Removes the plain-file install lock `lock` that flock(1) held before installLock's scheme, answering true, or
   answers false while a build holds it. flock(1) exists wherever that file was made, since it made it. */
function legacyLockRemoved(lock) {
  const r = run("flock", ["-n", "-E", "75", lock, "rm", "-f", "--", lock]);
  if (r.error) throw new Error("[native-host] flock(1) could not run on the legacy install lock " + lock + ": " +
                               r.error.message);
  if (r.status === 0) return true;
  if (r.status === 75) return false;
  throw new Error("[native-host] removing the legacy install lock " + lock + " failed (" + r.status + "): " + r.stderr);
}

/* Takes `target`'s install lock and answers its release. The lock is a directory published by one rename, with
   its holder's process id already inside, so it appears whole or not at all on every OS (flock(1) is Linux's
   alone). A waiter takes over a lock whose holder's process is gone, by moving it aside and checking that what it
   moved is still that holder's; anything else is two takers racing over one dead holder, which is refused. */
function installLock(target) {
  const lock = join(target, ".apiclient-install.lock"), mine = lock + "." + process.pid;
  const holder = (dir) => Number(readFileSync(join(dir, "pid"), "utf8"));
  mkdirSync(mine);
  writeFileSync(join(mine, "pid"), String(process.pid));
  const nap = new Int32Array(new SharedArrayBuffer(4));
  for (let waited = false; ; waited = true) {
    try {
      renameSync(mine, lock);
      return () => rmSync(lock, { recursive: true });
    } catch (e) {
      /* POSIX refuses a rename onto a non-empty directory with EEXIST or ENOTEMPTY, Windows with EPERM, and onto
         a file with ENOTDIR: the plain file flock(1) locked before this scheme, which a build at an older revision
         still makes. That file is removed under its own flock, so a holder is waited for and never displaced. */
      if (e.code === "ENOTDIR") {
        if (legacyLockRemoved(lock)) continue;
        if (!waited) console.log("[native-host] waiting for an older build's flock(1) install lock on " + target);
        Atomics.wait(nap, 0, 0, 500);
        continue;
      }
      if (!["EEXIST", "ENOTEMPTY", "EPERM"].includes(e.code)) throw e;
    }
    let pid;
    try { pid = holder(lock); } catch (e) { if (e.code === "ENOENT") continue; throw e; }
    if (!alive(pid)) {
      const aside = lock + ".dead." + process.pid;
      try { renameSync(lock, aside); } catch (e) { if (e.code === "ENOENT") continue; throw e; }
      if (holder(aside) !== pid)
        throw new Error("[native-host] the install lock of " + target + " changed holder while its dead holder " +
                        pid + " was being replaced; another build took it over at the same instant");
      rmSync(aside, { recursive: true });
      continue;
    }
    if (!waited) console.log("[native-host] waiting for process " + pid + "'s install lock on " + target);
    Atomics.wait(nap, 0, 0, 500);
  }
}

/* `cargo build <args>` in the workspace at `root` into `target` under `env`, then each [from, to] of `copies`
   (paths in the target, then out of it) copied, with the target's install lock held across both, so no build
   of another checkout replaces an artifact between its build and its copy. Answers whether both succeeded. */
function lockedBuild(root, target, env, args, copies) {
  mkdirSync(target, { recursive: true });
  console.log("[native-host] cargo build " + args.join(" ") + " (target " + target + ", locked with its copies)");
  const release = installLock(target);
  try {
    const c = run("cargo", ["build", ...args], { cwd: join(root, "host"), env, stdio: ["ignore", "inherit", "inherit"] });
    if (c.error) throw new Error("[native-host] cargo could not run: " + c.error.message);
    if (c.status !== 0) return false;
    for (const [from, to] of copies) copyFileSync(from, to);
    return true;
  } finally {
    release();
  }
}

/* An executable's file name on this OS. */
const exe = (name) => (process.platform === "win32" ? name + ".exe" : name);

/* Where a checkout's drivers are installed out of the shared target. */
const driverDir = (root) => join(root, "engine", "host", "out", "native-drivers");

/* An oracle driver under testing/native, built as the example `name` of the workspace package `pkg` in the
   host-dev profile (debug assertions armed) and installed in the checkout, answering the installed path. `env`
   adds what the package's build script reads (host/net's names the network stack). */
export function hostExample(root, store, pkg, name, env = {}) {
  const target = cargoTarget(root, store), to = join(driverDir(root), exe(name));
  mkdirSync(driverDir(root), { recursive: true });
  if (!lockedBuild(root, target, { ...process.env, ...env, CARGO_TARGET_DIR: target,
                                    APICLIENT_REVISION: sourceRevision(root) },
                   ["--locked", "--profile", "host-dev", "-p", pkg, "--example", name],
                   [[join(target, "host-dev", "examples", exe(name)), to]]))
    throw new Error("[native-host] cargo did not build and install the example " + name);
  return to;
}

/* The binary `name` of the workspace package `pkg`, built and installed as hostExample installs an example. */
export function hostBin(root, store, pkg, name, env = {}) {
  const target = cargoTarget(root, store), to = join(driverDir(root), exe(name));
  mkdirSync(driverDir(root), { recursive: true });
  if (!lockedBuild(root, target, { ...process.env, ...env, CARGO_TARGET_DIR: target,
                                    APICLIENT_REVISION: sourceRevision(root) },
                   ["--locked", "--profile", "host-dev", "-p", pkg, "--bin", name],
                   [[join(target, "host-dev", exe(name)), to]]))
    throw new Error("[native-host] cargo did not build and install the binary " + name);
  return to;
}

/* The archive of the workspace package `pkg`, whose crate is a staticlib a native engine links, in the engine's regime (`dev`:
   the host-dev profile), built and installed as hostExample installs an example. */
export function hostStaticLib(root, store, pkg, dev) {
  const target = cargoTarget(root, store), profile = dev ? "host-dev" : "release";
  const lib = "lib" + pkg.replaceAll("-", "_") + ".a", to = join(driverDir(root), profile + "-" + lib);
  mkdirSync(driverDir(root), { recursive: true });
  if (!lockedBuild(root, target, { ...process.env, CARGO_TARGET_DIR: target, APICLIENT_REVISION: sourceRevision(root) },
                   ["--locked", "--profile", profile, "-p", pkg, "--lib"], [[join(target, profile, lib), to]]))
    throw new Error("[native-host] cargo did not build and install the archive of " + pkg);
  return to;
}

/* Asserts that the installed binary at `bin` states the source revision `revision` on `--version`. */
function assertRevision(bin, name, revision) {
  const v = run(bin, ["--version"]);
  const want = name + " " + revision + "\n";
  if (v.status !== 0 || v.stdout !== want)
    throw new Error("[native-host] CHECK failed: the installed " + bin + " answers `--version` with " +
                    JSON.stringify(v.stdout) + " (status " + v.status + "), not " + JSON.stringify(want) +
                    ": it was not compiled from the revision this build installed it for");
}

/* The engine module `wasm` compiled for the machines of this platform into qjs.cwasm beside it, by the host workspace's
   own compiler (host/engine/src/bin/compile-engine.rs); answers the digests it printed, or null where cargo refused. */
function compileEngine(root, target, env, profile, pkgs, wasm, store) {
  const bin = join(target, profile, exe("compile-engine")), here = join(driverDir(root), exe("compile-engine"));
  mkdirSync(driverDir(root), { recursive: true });
  // The host's own packages are named too, so cargo resolves the dependencies' features as in the host's build and
  // compiles wasmtime once for both.
  if (!lockedBuild(root, target, env, ["--locked", "--profile", profile, ...pkgs, "-p", "apiclient-engine", "--bin",
                                       "compile-engine"], [[bin, here]])) return null;
  const c = run(here, [wasm, store.dir, compiledBeside(wasm)], { stdio: ["ignore", "pipe", "inherit"] });
  const digests = (c.stdout || "").trim();
  if (c.status !== 0 || !/^[0-9a-f]{64} [0-9a-f]{64}$/.test(digests))
    throw new Error("[native-host] compile-engine over " + wasm + " answered status " + c.status + " and " +
                    JSON.stringify(c.stdout) + ", not two digests");
  return digests;
}

/* Where the compiled module of the engine module `wasm` stands, which the host built with it runs. */
export const compiledBeside = (wasm) => join(dirname(wasm), "qjs.cwasm");

/* The host crate compiled into `out`, to run the engine module `wasm`, in check.h's regime (`dev`: the host-dev profile, debug assertions armed;
   else release), after `cargo fmt --check` and `cargo clippy -D warnings` over every target of the package,
   the drivers under testing/native included. Answers { ok, why }, `why` naming the step that refused. */
export function buildNativeHost(root, store, dev, out, wasm) {
  const crate = join(root, "host");
  const target = cargoTarget(root, store);
  const profile = dev ? "host-dev" : "release";
  const revision = sourceRevision(root);
  const env = { ...process.env, CARGO_TARGET_DIR: target, APICLIENT_REVISION: revision };
  const pkgs = ["-p", "apiclient-host", "-p", "apiclient-net-process"];
  const steps = [["fmt", "--check"],
                 ["clippy", "--locked", "--profile", profile, ...pkgs, "--all-targets", "--", "-D", "warnings"]];
  for (const args of steps) {
    console.log("[native-host] cargo " + args.join(" ") + " (target " + target + ")");
    const c = run("cargo", args, { cwd: crate, env, stdio: ["ignore", "inherit", "inherit"] });
    if (c.status !== 0) return { ok: false, why: "cargo " + args[0] + " rc=" + c.status };
  }
  const module = compileEngine(root, target, env, profile, pkgs, wasm, store);
  if (module === null) return { ok: false, why: "cargo build of compile-engine" };
  if (!lockedBuild(root, target, { ...env, APICLIENT_ENGINE_MODULE: module },
                   ["--locked", "--profile", profile, ...pkgs, "--bin", "apiclient-host", "--bin",
                    "apiclient-net-process"],
                   [[join(target, profile, "apiclient-host"), out],
                    [join(target, profile, "apiclient-net-process"), netProcessBeside(out)]]))
    return { ok: false, why: "cargo build or its install" };
  assertRevision(out, "apiclient-host", revision);
  assertRevision(netProcessBeside(out), "apiclient-net-process", revision);
  console.log("[native-host] OK -> " + out + " and " + netProcessBeside(out) + " (" + profile + ", revision " +
              revision + ")");
  return { ok: true };
}

/* The network process is installed beside the host binary that starts it. */
const netProcessBeside = (bin) => join(dirname(bin), "apiclient-net-process");

/* The host's `--additional-trust-anchors` for a run that reaches real servers: the PEM file APICLIENT_CA_BUNDLE
   names, such as a TLS-intercepting proxy's CA, as Chrome's enterprise policy adds one; none when it is unset,
   the verifier then trusting the Chrome Root Store alone. */
export const trustAnchorArgs = () =>
  process.env.APICLIENT_CA_BUNDLE ? ["--additional-trust-anchors", process.env.APICLIENT_CA_BUNDLE] : [];

/* A result document's `environment` (solver/env_record.c's env_record_json: an array of { api, call, value }) as
   the `api call value` lines the host's `--environment` states. */
export function environmentLines(environment) {
  if (!Array.isArray(environment) || environment.length === 0)
    throw new Error("[native-host] a result's `environment` is not a non-empty array; env_record_json writes one " +
                    "holding the wall clock the zone states at least");
  return environment.map((e) => {
    if (typeof e.api !== "string" || !/^[a-z-]+$/.test(e.api) || !Number.isInteger(e.call) || e.call < 0 ||
        typeof e.value !== "string" || !/^\S+$/.test(e.value))
      throw new Error("[native-host] a result's environment entry " + JSON.stringify(e) + " is not an { api, call, " +
                      "value } a line can state");
    return e.api + " " + e.call + " " + e.value + "\n";
  }).join("");
}

/* One run of the host over the fixture document `html` at `url`. `engine` is `{ wasm }`, the engine module whose
   compiled form the host keeps in the object store `store`, or `{ native }`, the native engine program the host
   runs as its engine process (`--engine-native`, the development vehicle), in a fresh profile. `environment` is
   null, for the zone's own draw, or a recorded run's environment lines (environmentLines), which this run
   re-executes under. Answers the run's captured stdout, stderr and termination. */
export function runNativeHost(bin, engine, url, html, environment) {
  if (("wasm" in engine) === ("native" in engine))
    throw new Error("[native-host] a host run names one engine, a wasm module or a native program");
  if (environment !== null && typeof environment !== "string")
    throw new Error("[native-host] a host run's environment is null or a recorded run's lines");
  const rec = documentRecord(url, "native_host", "content-type: text/html; charset=utf-8\n", Buffer.from(html));
  const eng = "compiled" in engine ? ["--engine", engine.compiled] : ["--engine-native", engine.native];
  const dir = mkdtempSync(join(tmpdir(), "native-host-"));
  const userData = join(dir, "profile");
  const env = [];
  if (environment !== null) {
    writeFileSync(join(dir, "environment"), environment);
    env.push("--environment", join(dir, "environment"));
  }
  const r = run(bin, [...eng, "--user-data-dir", userData, "--net-process", netProcessBeside(bin), ...env], { input: rec + "\n" });
  rmSync(dir, { recursive: true, force: true });
  return r;
}

/* The fixture document the mode runs: inline script only, so no request leaves it and the run needs no egress.
   One branch over absent app state (`state.admin`, which forks) writes a different DOM text in each arm, and
   a second over the first arm's write reads it back, so the run forks, isolates per-flow DOM writes and joins
   both worlds into one result. */
export const HOST_FIXTURE = {
  url: "https://fixture.invalid/native-host",
  html: "<!doctype html><html><head><title>native host</title></head><body><p id=\"who\">nobody</p>" +
        "<script>var cfg = { admin: state.admin };" +
        " document.getElementById('who').textContent = cfg.admin ? 'ADMIN' : 'PUBLIC';" +
        " document.title = document.getElementById('who').textContent + ':' + document.title;</script>" +
        "</body></html>",
};

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const engineDir = dirname(fileURLToPath(import.meta.url));
  if (process.argv.length !== 3 || process.argv[2] !== "--revision") {
    console.error("usage: node engine/native_host.mjs --revision");
    process.exit(2);
  }
  console.log(sourceRevision(resolve(engineDir, "..")));
}
