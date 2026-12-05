/* The native host's build (`node engine/build.mjs native-host`): the host crate's lint, format check and
 * compile, and one run of it over a fixture document against the production ABI artifact build.mjs just linked.
 *
 * The host is host/, one Rust package cargo builds `--locked` from crates.io at the versions Cargo.lock pins.
 * cargo's target directory is its own cache of the compiled dependencies (wasmtime takes minutes): it sits
 * beside the object store, named by a hash of the lock and the Rust toolchain's version text, so a build whose
 * lock and toolchain did not move recompiles only the host's own sources. CARGO_TARGET_DIR, where set, names
 * it instead, for a lane that keeps its own. */

import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { copyFileSync, existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { curlImpersonate } from "./curl_impersonate.mjs";
import { documentRecord } from "./top_level_facts.mjs";

const run = (cmd, args, opts) => spawnSync(cmd, args, { encoding: "utf8", maxBuffer: 1 << 28, ...opts });

/* The workspace's target directory for the object store `store`, as the header states. */
export function cargoTarget(root, store) {
  const rustc = run("rustc", ["-vV"]);
  if (rustc.status !== 0) throw new Error("[native-host] rustc is not runnable: " + (rustc.stderr || rustc.error));
  const id = createHash("sha256").update(readFileSync(join(root, "host", "Cargo.lock"))).update(rustc.stdout)
    .digest("hex").slice(0, 32);
  return process.env.CARGO_TARGET_DIR || join(dirname(store.dir), "cargo-host-" + id);
}

/* An oracle driver under testing/native, built as the example `name` of the workspace package `pkg` in the
   host-dev profile (debug assertions armed), answering the binary's path. cargo decides what is stale. `env`
   adds what the package's build script reads (host/net's names the network stack). */
export function hostExample(root, store, pkg, name, env = {}) {
  const target = cargoTarget(root, store);
  const c = run("cargo", ["build", "--locked", "--profile", "host-dev", "-p", pkg, "--example", name],
                { cwd: join(root, "host"), env: { ...process.env, ...env, CARGO_TARGET_DIR: target },
                  stdio: ["ignore", "inherit", "inherit"] });
  if (c.status !== 0) throw new Error("[native-host] cargo did not build the example " + name + " (rc=" + c.status + ")");
  return join(target, "host-dev", "examples", name);
}

/* The binary `name` of the workspace package `pkg`, built as hostExample builds an example, answering its path. */
export function hostBin(root, store, pkg, name, env = {}) {
  const target = cargoTarget(root, store);
  const c = run("cargo", ["build", "--locked", "--profile", "host-dev", "-p", pkg, "--bin", name],
                { cwd: join(root, "host"), env: { ...process.env, ...env, CARGO_TARGET_DIR: target },
                  stdio: ["ignore", "inherit", "inherit"] });
  if (c.status !== 0) throw new Error("[native-host] cargo did not build the binary " + name + " (rc=" + c.status + ")");
  return join(target, "host-dev", name);
}

/* The host crate compiled into `out` in check.h's regime (`dev`: the host-dev profile, debug assertions armed;
   else release), after `cargo fmt --check` and `cargo clippy -D warnings` over every target of the package,
   the drivers under testing/native included. Answers { ok, why }, `why` naming the step that refused. */
export function buildNativeHost(root, store, dev, out) {
  const crate = join(root, "host");
  const target = cargoTarget(root, store);
  const profile = dev ? "host-dev" : "release";
  const env = { ...process.env, ...curlEnv(store), CARGO_TARGET_DIR: target };
  const pkgs = ["-p", "apiclient-host", "-p", "apiclient-net-process"];
  const steps = [["fmt", "--check"],
                 ["clippy", "--locked", "--profile", profile, ...pkgs, "--all-targets", "--", "-D", "warnings"],
                 ["build", "--locked", "--profile", profile, ...pkgs, "--bin", "apiclient-host", "--bin", "apiclient-net-process"]];
  for (const args of steps) {
    console.log("[native-host] cargo " + args.join(" ") + " (target " + target + ")");
    const c = run("cargo", args, { cwd: crate, env, stdio: ["ignore", "inherit", "inherit"] });
    if (c.status !== 0) return { ok: false, why: "cargo " + args[0] + " rc=" + c.status };
  }
  copyFileSync(join(target, profile, "apiclient-host"), out);
  copyFileSync(join(target, profile, "apiclient-net-process"), netProcessBeside(out));
  console.log("[native-host] OK -> " + out + " and " + netProcessBeside(out) + " (" + profile + ")");
  return { ok: true };
}

/* What host/net_process's build.rs reads: the stack engine/curl_impersonate.mjs keeps in `store`. */
export function curlEnv(store) {
  const t = curlImpersonate(store);
  return { APICLIENT_CURL_INCLUDE: t.include, APICLIENT_CURL_LIB: t.lib, APICLIENT_CURL_LIBS: t.libs.join(" ") };
}

/* The network process is installed beside the host binary that starts it. */
const netProcessBeside = (bin) => join(dirname(bin), "apiclient-net-process");

/* The system's CA bundle, which the network process reads after it sandboxes itself. */
export const CA_BUNDLE = "/etc/ssl/certs/ca-certificates.crt";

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
export function runNativeHost(bin, engine, url, html, store, environment) {
  if (!existsSync(CA_BUNDLE)) throw new Error("[native-host] no CA bundle at " + CA_BUNDLE);
  if (("wasm" in engine) === ("native" in engine))
    throw new Error("[native-host] a host run names one engine, a wasm module or a native program");
  if (environment !== null && typeof environment !== "string")
    throw new Error("[native-host] a host run's environment is null or a recorded run's lines");
  const rec = documentRecord(url, "native_host", "content-type: text/html; charset=utf-8\n", Buffer.from(html));
  const eng = "wasm" in engine ? ["--engine", engine.wasm, "--store", store.dir] : ["--engine-native", engine.native];
  const dir = mkdtempSync(join(tmpdir(), "native-host-"));
  const userData = join(dir, "profile");
  const env = [];
  if (environment !== null) {
    writeFileSync(join(dir, "environment"), environment);
    env.push("--environment", join(dir, "environment"));
  }
  const r = run(bin, [...eng, "--user-data-dir", userData, "--net-process", netProcessBeside(bin), "--ca-bundle", CA_BUNDLE,
                      ...env], { input: rec + "\n" });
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
