/* The native host's build (`node engine/build.mjs native-host`): its embedded runtime, its compile and link,
 * and one run of it over a fixture document against the production ABI artifact build.mjs just linked.
 *
 * The runtime is host/wasmtime, a static library cargo builds from crates.io at the versions Cargo.lock pins.
 * It is stored in the object store under a name hashed from the lock, the manifest and the Rust toolchain's own
 * version text, so a build whose inputs did not move links the stored library; cargo's target directory is
 * beside the store and removed once the library and its headers are published. */

import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { cpSync, existsSync, mkdirSync, readdirSync, readFileSync, renameSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { lexborNativeArchive } from "./lexbor_source.mjs";
import { documentRecord } from "./top_level_facts.mjs";

const run = (cmd, args, opts) => spawnSync(cmd, args, { encoding: "utf8", maxBuffer: 1 << 28, ...opts });

/* The runtime library and its include directory, built or taken from the store. Answers { lib, include, libs },
   where `libs` is the native libraries rustc states the static library needs. */
export function wasmtimeRuntime(root, objDir) {
  const crate = join(root, "host", "wasmtime");
  const rustc = run("rustc", ["-vV"]);
  if (rustc.status !== 0) throw new Error("[native-host] rustc is not runnable: " + (rustc.stderr || rustc.error));
  const id = createHash("sha256").update(readFileSync(join(crate, "Cargo.lock")))
    .update(readFileSync(join(crate, "Cargo.toml"))).update(readFileSync(join(crate, "src", "lib.rs")))
    .update(rustc.stdout).digest("hex").slice(0, 16);
  const home = join(objDir, "wasmtime-" + id);
  const lib = join(home, "libapiclient_wasmtime.a"), include = join(home, "include"), libsFile = join(home, "libs");
  if (existsSync(lib) && existsSync(include) && existsSync(libsFile)) {
    console.log("[native-host] runtime " + id + " (stored) -> " + home);
    return { lib, include, libs: readFileSync(libsFile, "utf8").trim().split(/\s+/) };
  }
  const target = join(dirname(objDir), "wasmtime-target-" + id);
  console.log("[native-host] building the runtime " + id + " with cargo (wasmtime's C API, ~minutes) in " + target);
  const b = run("cargo", ["rustc", "--release", "--locked", "--", "--print", "native-static-libs"],
                { cwd: crate, env: { ...process.env, CARGO_TARGET_DIR: target }, stdio: ["ignore", "inherit", "pipe"] });
  process.stderr.write(b.stderr || "");
  if (b.status !== 0) throw new Error("[native-host] cargo did not build the runtime (rc=" + b.status + ")");
  const note = /native-static-libs: (.*)$/m.exec(b.stderr);
  if (!note) throw new Error("[native-host] rustc printed no native-static-libs note for the runtime");
  const build = join(target, "release", "build");
  const outs = readdirSync(build).filter((d) => d.startsWith("wasmtime-c-api-impl-"))
    .map((d) => join(build, d, "out", "include")).filter((d) => existsSync(join(d, "wasmtime", "conf.h")));
  if (outs.length !== 1)
    throw new Error("[native-host] the runtime build left " + outs.length + " generated include directories " +
                    "(wasmtime-c-api-impl's build.rs writes one); expected exactly one");
  const tmp = home + ".tmp-" + process.pid;
  mkdirSync(tmp, { recursive: true });
  cpSync(join(target, "release", "libapiclient_wasmtime.a"), join(tmp, "libapiclient_wasmtime.a"));
  cpSync(outs[0], join(tmp, "include"), { recursive: true });
  writeFileSync(join(tmp, "libs"), note[1].trim() + "\n");
  renameSync(tmp, home);
  rmSync(target, { recursive: true, force: true });
  console.log("[native-host] runtime " + id + " -> " + home);
  return { lib, include, libs: note[1].trim().split(/\s+/) };
}

/* Compiles and links host/*.c against the runtime and Lexbor's native archive (the trusted zone's URL parser,
   which host/egress_url.c binds) into `out`. `dev` is check.h's regime word. */
export function linkNativeHost(root, runtime, dev, out) {
  const hostDir = join(root, "host");
  const lexbor = lexborNativeArchive(join(root, "engine"), "native-host");
  const sources = readdirSync(hostDir).filter((f) => f.endsWith(".c")).sort().map((f) => join(hostDir, f));
  const args = ["-std=gnu11", "-O2", "-g", "-Wall", "-Wextra", "-Werror", "-DAPICLIENT_DEV=" + (dev ? "1" : "0"),
                "-I", hostDir, "-I", join(root, "engine", "host"), "-I", join(root, "engine", "qjs"),
                "-I", join(root, "engine", "lexbor", "source"), "-I", runtime.include, ...sources, runtime.lib, lexbor,
                "-lcrypto", "-lm", ...runtime.libs, "-o", out];
  const c = run("clang", args, { stdio: ["ignore", "inherit", "inherit"] });
  if (c.status !== 0) return { ok: false, why: "clang rc=" + c.status };
  console.log("[native-host] OK -> " + out + "  (" + sources.length + " sources)");
  return { ok: true };
}

/* One run of the host over the fixture document `html` at `url`, against the engine module `wasm`. Answers the
   run's captured stdout, stderr and termination. */
export function runNativeHost(bin, wasm, url, html) {
  const rec = documentRecord(url, "native_host", "content-type: text/html; charset=utf-8\n", Buffer.from(html));
  return run(bin, ["--engine", wasm], { input: rec + "\n" });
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
