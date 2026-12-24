/* Chromium's zlib (src/third_party/zlib, zlib 1.4 with Chromium's changes and its chromeconf.h, which prefixes
 * every exported name with Cr_z_), the inflater a WOFF table is decoded with (core/fonts/woff_decoder.c), built from the followed Chromium's own tree
 * into the object store.
 *
 * The pin is the directory's git tree id at tools/followed_chromium.json's tag (tools/chromium_dir.mjs checks
 * it against the tag's listing and against the bytes fetched). The sources and defines are BUILD.gn's `zlib`
 * component on its arm for a CPU with neither x86 nor NEON optimizations, the one the shipped wasm64 engine is,
 * so the native vehicle runs the same code: the component's .c sources plus inflate.c, CPU_NO_SIMD, and
 * zlib_internal_config's ZLIB_IMPLEMENTATION (no ZLIB_DEBUG, as a release Chromium; no DEFLATE_COMPARE256_64LE,
 * which zlib_compare256_config gives x64 and arm64 alone). The result is the tree `zlib-<32 hex>`, named by a
 * hash of this file (which holds the pin), the followed version, the target and its compiler. */

import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { cpSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { basename, dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { chromiumDir, followedChromium } from "../tools/chromium_dir.mjs";
import { toolIdentity } from "./obj_store.mjs";

const SELF = fileURLToPath(import.meta.url);
const PATH = "third_party/zlib";
const TREE = "4308e02c530bd5b1e43b8c23e24a9c3b1bca49a7";
const VERSION = "1.4";
/* The headers a consumer (core/fonts/woff_decoder.c) includes: zlib.h, zconf.h and the chromeconf.h zconf.h reads. */
const HEADERS = ["zlib.h", "zconf.h", "chromeconf.h"];
/* BUILD.gn's -O3 (zlib_internal_config's optimize_speed) for a release build. */
const CFLAGS = ["-std=c11", "-O3", "-w"];

const run = (cmd, args, opts) => spawnSync(cmd, args, { encoding: "utf8", maxBuffer: 1 << 28, ...opts });
function must(r, what) {
  if (r.status !== 0)
    throw new Error("[zlib] " + what + " failed (rc=" + r.status + (r.error ? ", " + r.error.message : "") + ")\n" +
                    (r.stderr || "").slice(-4000));
  return r.stdout || "";
}

/* BUILD.gn's `zlib` component on the no-SIMD arm: its .c sources plus inflate.c, and the defines that arm and
   zlib_internal_config give, each read from the file so a moved arm refuses rather than compiles stale. */
function chromiumConfig(gn) {
  const at = gn.indexOf('\ncomponent("zlib") {');
  if (at < 0) throw new Error("[zlib] BUILD.gn has no component(\"zlib\")");
  const body = gn.slice(at, gn.indexOf("\n}\n", at));
  const list = /\n  sources = \[([^\]]*)\]/.exec(body);
  if (!list) throw new Error("[zlib] BUILD.gn's zlib component has no sources list");
  const sources = [...list[1].matchAll(/"([^"]+\.c)"/g)].map((x) => x[1]);
  if (!/if \(!use_x86_x64_optimizations && !use_arm_neon_optimizations\) \{[^}]*defines \+= \[ "CPU_NO_SIMD" \]/.test(body))
    throw new Error("[zlib] BUILD.gn's zlib component no longer defines CPU_NO_SIMD on the arm with no optimizations");
  if (!/\} else \{\n    sources \+= \[ "inflate\.c" \]\n  \}/.test(body))
    throw new Error("[zlib] BUILD.gn's zlib component no longer adds inflate.c on the arm with no optimizations");
  if (!/config\("zlib_internal_config"\) \{\n  defines = \[ "ZLIB_IMPLEMENTATION" \]/.test(gn))
    throw new Error("[zlib] BUILD.gn's zlib_internal_config no longer defines ZLIB_IMPLEMENTATION alone");
  return { sources: [...sources, "inflate.c"], defines: ["CPU_NO_SIMD", "ZLIB_IMPLEMENTATION"] };
}

function treeId(target) {
  return createHash("sha256").update(readFileSync(SELF)).update("\0" + followedChromium() + "\0" + target.name)
    .update(toolIdentity(target.name + " cc", target.cc, ["-v"], /clang version/, target.flags, target.unroot))
    .update(toolIdentity(target.name + " ar", target.ar, ["--version"], /LLVM/, [], target.unroot))
    .digest("hex").slice(0, 32);
}

/* The stored tree for `target` (engine/icu.mjs's target shape): its include directory and its archive. Built
   first on a miss. */
export function zlib(store, target) {
  const id = treeId(target), name = "zlib-" + id;
  const answer = (home) => ({ name, include: join(home, "include"), libs: [join(home, "lib", "libz.a")],
                              version: JSON.parse(readFileSync(join(home, "version.json"), "utf8")) });
  const hit = store.pinTree(name);
  if (hit) { console.log("[zlib] " + target.name + " " + id + " (stored) -> " + hit); return answer(hit); }

  const work = join(dirname(store.dir), "zlib-work-" + id + "." + process.pid), src = join(work, "src");
  rmSync(work, { recursive: true, force: true });
  mkdirSync(work, { recursive: true });
  const got = chromiumDir(PATH, TREE, src);
  console.log("[zlib] building " + target.name + " " + id + " from " + PATH + " tree " + TREE + " (Chromium " + got.tag + ")");
  const ver = /^#define ZLIB_VERSION "([^"]+)"$/m.exec(readFileSync(join(src, "zlib.h"), "utf8"));
  if (!ver || ver[1] !== VERSION) throw new Error("[zlib] zlib.h is zlib " + (ver && ver[1]) + ", pinned " + VERSION);
  const cfg = chromiumConfig(readFileSync(join(src, "BUILD.gn"), "utf8"));

  const objs = join(work, "obj"), tmp = store.tmp("zlib");
  mkdirSync(objs, { recursive: true });
  mkdirSync(join(tmp, "lib"), { recursive: true });
  const out = cfg.sources.map((s, i) => join(objs, i + "-" + basename(s).replace(/\.c$/, ".o")));
  cfg.sources.forEach((s, i) => must(run(target.cc, [...target.flags, ...CFLAGS, ...cfg.defines.map((d) => "-D" + d),
                                                     "-I", src, "-c", join(src, s), "-o", out[i]]), "cc " + s));
  must(run(target.ar, ["rcs", join(tmp, "lib", "libz.a"), ...out]), "ar libz");
  mkdirSync(join(tmp, "include"), { recursive: true });
  for (const h of HEADERS) cpSync(join(src, h), join(tmp, "include", h));
  writeFileSync(join(tmp, "version.json"),
                JSON.stringify({ zlib: VERSION, chromium: got.tag, tree: TREE, sources: cfg.sources.length }) + "\n");
  const pin = store.publishTree(tmp, name);
  rmSync(work, { recursive: true, force: true });
  console.log("[zlib] " + target.name + " " + id + " -> " + pin);
  return answer(pin);
}
