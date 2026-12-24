/* libwebp, the WebP decoder the followed Chromium decodes WebP with (Blink's WEBPImageDecoder over WebPDemux and
 * WebPIDecoder), built from pinned sources into the object store.
 *
 * The pin is the libwebp commit the DEPS of tools/followed_chromium.json's Chromium clones into
 * src/third_party/libwebp/src, fetched by git and checked by its commit id; a build reads that DEPS again and
 * refuses a pin it does not name. The sources and defines are those of Chromium's own third_party/libwebp/BUILD.gn
 * at the same tag, read from it at build time: the decoder, demuxer, utilities and DSP libraries, with the x86 SIMD
 * libraries and their flags on an x64 native target, as Chromium builds them for x64. The encoder and muxer are not
 * compiled, since nothing here encodes. WEBP_USE_THREAD is left out of the wasm64 build, whose instance is one
 * thread; the decoder spawns a worker only when its caller sets `use_threads`, which Blink does not. The result is
 * the tree `libwebp-<32 hex>`, named by a hash of this file (which holds the pin), the followed version, the target
 * and its compiler. */

import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { cpSync, mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { basename, dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { toolIdentity } from "./obj_store.mjs";

const SELF = fileURLToPath(import.meta.url);
const ENGINE = dirname(SELF);
const REPO = "https://chromium.googlesource.com/webm/libwebp.git";
const COMMIT = "68dd1c3040d500f56fe7ffb754b1813fb64b5887";
const DEPS_URL = (tag) => "https://chromium.googlesource.com/chromium/src/+/refs/tags/" + tag + "/DEPS?format=TEXT";
const GN_URL = (tag) => "https://chromium.googlesource.com/chromium/src/+/refs/tags/" + tag +
                        "/third_party/libwebp/BUILD.gn?format=TEXT";
/* The libraries compiled, and the x86 SIMD ones with the flag BUILD.gn gives each. */
const LIBRARIES = ["libwebp_dec", "libwebp_demux", "libwebp_utils", "libwebp_dsp"];
const SIMD = { libwebp_dsp_sse2: "-msse2", libwebp_dsp_sse41: "-msse4.1", libwebp_dsp_avx2: "-mavx2" };
const SIMD_DEFINES = ["WEBP_HAVE_SSE2", "WEBP_HAVE_SSE41", "WEBP_HAVE_AVX2"];
const CFLAGS = ["-std=c11", "-O2", "-w"];

const run = (cmd, args, opts) => spawnSync(cmd, args, { encoding: "utf8", maxBuffer: 1 << 28, ...opts });
function must(r, what) {
  if (r.status !== 0)
    throw new Error("[libwebp] " + what + " failed (rc=" + r.status + (r.error ? ", " + r.error.message : "") +
                    ")\n" + (r.stderr || "").slice(-4000));
  return r.stdout || "";
}
const followed = () => JSON.parse(readFileSync(join(ENGINE, "..", "tools", "followed_chromium.json"), "utf8")).fullVersion;
const gitiles = (url, what) => Buffer.from(must(run("curl", ["-fsSL", "--retry", "3", url]), "curl " + what), "base64")
  .toString("utf8");

/* The libwebp commit the followed Chromium's DEPS clones into src/third_party/libwebp/src. */
function depsCommit(tag) {
  const m = /'src\/third_party\/libwebp\/src':\s*\n\s*Var\('chromium_git'\) \+ '\/webm\/libwebp\.git' \+ '@' \+\s*'([0-9a-f]{40})'/
    .exec(gitiles(DEPS_URL(tag), "DEPS " + tag));
  if (!m) throw new Error("[libwebp] the DEPS of Chromium " + tag + " clones no webm/libwebp.git at a commit");
  return m[1];
}

/* Chromium's libwebp targets: each listed library's `.c` sources, its private config's defines (with the
   platform arms Linux takes: no WEBP_REDUCE_SIZE, WEBP_REDUCE_CSP) and, for x64, the SIMD libraries. */
function chromiumConfig(tag, x64) {
  const gn = gitiles(GN_URL(tag), "third_party/libwebp/BUILD.gn " + tag);
  const block = (head) => {
    const at = gn.indexOf(head);
    if (at < 0) throw new Error("[libwebp] BUILD.gn has no " + head);
    return gn.slice(at, gn.indexOf("\n}\n", at));
  };
  const sources = (lib) => {
    const m = /\n  sources = \[([^\]]*)\]/.exec(block('static_library("' + lib + '") {'));
    if (!m) throw new Error("[libwebp] BUILD.gn's " + lib + " has no sources list");
    return [...m[1].matchAll(/"([^"]+\.c)"/g)].map((x) => x[1]);
  };
  const cfg = block('config("libwebp_config") {');
  const d = /defines = \[([^\]]*)\]/.exec(cfg);
  if (!d || !/defines \+= \[ "WEBP_REDUCE_SIZE" \]/.test(cfg) || !/defines \+= \[ "WEBP_REDUCE_CSP" \]/.test(cfg))
    throw new Error("[libwebp] BUILD.gn's libwebp_config no longer has the defines and platform arms this file reads");
  const defines = [...[...d[1].matchAll(/"([^"]+)"/g)].map((x) => x[1]), "WEBP_REDUCE_CSP"];
  const dsp = block('static_library("libwebp_dsp") {');
  for (const s of SIMD_DEFINES) if (!dsp.includes('"' + s + '"')) throw new Error("[libwebp] libwebp_dsp no longer defines " + s);
  const units = LIBRARIES.flatMap((lib) => sources(lib).map((s) => ({ src: s, flags: lib === "libwebp_dsp" && x64 ? SIMD_DEFINES : [] })));
  if (x64)
    for (const [lib, flag] of Object.entries(SIMD)) {
      if (!block('static_library("' + lib + '") {').includes('"' + flag + '"'))
        throw new Error("[libwebp] BUILD.gn's " + lib + " no longer compiles with " + flag);
      units.push(...sources(lib).map((s) => ({ src: s, flags: [flag] })));
    }
  return { units, defines };
}

function gitCommit(url, commit, dir) {
  rmSync(dir, { recursive: true, force: true });
  must(run("git", ["init", "-q", dir]), "git init " + dir);
  must(run("git", ["-C", dir, "fetch", "-q", "--depth", "1", url, commit]), "git fetch " + url + " " + commit);
  const got = must(run("git", ["-C", dir, "rev-parse", "FETCH_HEAD^{commit}"]), "git rev-parse").trim();
  if (got !== commit) throw new Error("[libwebp] " + url + " answered " + got + " for commit " + commit);
  must(run("git", ["-C", dir, "checkout", "-q", "--detach", commit]), "git checkout " + commit);
}

function treeId(target) {
  return createHash("sha256").update(readFileSync(SELF)).update("\0" + followed() + "\0" + target.name)
    .update(toolIdentity(target.name + " cc", target.cc, ["-v"], /clang version/, target.flags, target.unroot))
    .update(toolIdentity(target.name + " ar", target.ar, ["--version"], /LLVM/, [], target.unroot))
    .digest("hex").slice(0, 32);
}

/* The stored tree for `target` (engine/icu.mjs's target shape): its include directory (libwebp's public headers
   under webp/) and its archive. Built first on a miss. */
export function libwebp(store, target) {
  const id = treeId(target), name = "libwebp-" + id;
  const answer = (home) => ({ include: join(home, "include"), libs: [join(home, "lib", "libwebp.a")],
                              version: JSON.parse(readFileSync(join(home, "version.json"), "utf8")) });
  const hit = store.pinTree(name);
  if (hit) { console.log("[libwebp] " + target.name + " " + id + " (stored) -> " + hit); return answer(hit); }

  const tag = followed(), pinned = depsCommit(tag);
  if (pinned !== COMMIT)
    throw new Error("[libwebp] Chromium " + tag + " pins libwebp at " + pinned + "; this file pins " + COMMIT);
  const x64 = target.name !== "wasm64" && process.arch === "x64";
  const cfg = chromiumConfig(tag, x64);
  const work = join(dirname(store.dir), "libwebp-work-" + id + "." + process.pid);
  rmSync(work, { recursive: true, force: true });
  mkdirSync(work, { recursive: true });
  console.log("[libwebp] building " + target.name + " " + id + " from " + COMMIT + " (Chromium " + tag + ") in " + work);
  const src = join(work, "src");
  gitCommit(REPO, COMMIT, src);

  const defines = cfg.defines.filter((d) => target.name !== "wasm64" || d !== "WEBP_USE_THREAD");
  const flags = [...target.flags, ...CFLAGS, ...defines.map((d) => "-D" + d), "-I", src];
  const objs = join(work, "obj"), tmp = store.tmp("libwebp");
  mkdirSync(objs, { recursive: true });
  mkdirSync(join(tmp, "lib"), { recursive: true });
  const out = cfg.units.map((u, i) => join(objs, i + "-" + basename(u.src).replace(/\.c$/, ".o")));
  console.log("[libwebp] " + cfg.units.length + " sources");
  /* BUILD.gn names each file under third_party/libwebp, whose `src` is this clone. */
  cfg.units.forEach((u, i) => {
    const file = join(src, u.src.replace(/^src\//, ""));
    must(run(target.cc, [...flags, ...u.flags.map((f) => f.startsWith("-") ? f : "-D" + f), "-c", file, "-o", out[i]]),
         "cc " + file);
  });
  must(run(target.ar, ["rcs", join(tmp, "lib", "libwebp.a"), ...out]), "ar libwebp");
  mkdirSync(join(tmp, "include", "webp"), { recursive: true });
  for (const h of readdirSync(join(src, "src", "webp")).filter((f) => f.endsWith(".h")))
    cpSync(join(src, "src", "webp", h), join(tmp, "include", "webp", h));
  writeFileSync(join(tmp, "version.json"),
                JSON.stringify({ chromium: tag, commit: COMMIT, defines, sources: cfg.units.length }) + "\n");
  const pin = store.publishTree(tmp, name);
  rmSync(work, { recursive: true, force: true });
  console.log("[libwebp] " + target.name + " " + id + " -> " + pin);
  return answer(pin);
}
