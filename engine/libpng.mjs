/* libpng, the PNG decoder this engine decodes PNG with (core/image/png_image_decoder.h), built from the followed
 * Chromium's own copy (src/third_party/libpng, libpng 1.6.58 with Chromium's pnglibconf.h) into the object store,
 * over Chromium's zlib (engine/zlib.mjs).
 *
 * The pin is the directory's git tree id at engine/followed_chromium.json's tag (engine/chromium_dir.mjs checks
 * it against the tag's listing and against the bytes fetched). The sources and defines are BUILD.gn's
 * libpng_sources on its arm for a CPU with none of the x86, ARM, MIPS, LoongArch or POWER filter
 * optimizations, the one the shipped wasm64 engine is, so the native vehicle runs the same code: the listed .c
 * sources and PNG_SET_OPTION_SUPPORTED. The result is the tree `libpng-<32 hex>`, named by a hash of this file
 * (which holds the pin), zlib's tree name, the followed version, the target and its compiler; it answers both
 * archives, libpng's before zlib's. */

import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { cpSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { basename, dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { chromiumDir, followedChromium } from "./chromium_dir.mjs";
import { toolIdentity } from "./obj_store.mjs";
import { zlib } from "./zlib.mjs";

const SELF = fileURLToPath(import.meta.url);
const PATH = "third_party/libpng";
const TREE = "0320e4adc5fbeef17819952156df3275ad5e5af7";
const VERSION = "1.6.58";
/* The public headers: png.h and the two configuration headers it includes. */
const HEADERS = ["png.h", "pngconf.h", "pnglibconf.h"];
const CFLAGS = ["-std=c11", "-O2", "-w"];

const run = (cmd, args, opts) => spawnSync(cmd, args, { encoding: "utf8", maxBuffer: 1 << 28, ...opts });
function must(r, what) {
  if (r.status !== 0)
    throw new Error("[libpng] " + what + " failed (rc=" + r.status + (r.error ? ", " + r.error.message : "") + ")\n" +
                    (r.stderr || "").slice(-4000));
  return r.stdout || "";
}

/* BUILD.gn's libpng_sources: its .c sources and defines, with the check that every filter optimization sits
   behind a CPU arm, so the arm with none of them adds nothing. */
function chromiumConfig(gn) {
  const at = gn.indexOf('\nsource_set("libpng_sources") {');
  if (at < 0) throw new Error("[libpng] BUILD.gn has no source_set(\"libpng_sources\")");
  const body = gn.slice(at, gn.indexOf("\n}\n", at));
  const list = /\n  sources = \[([^\]]*)\]/.exec(body);
  if (!list) throw new Error("[libpng] BUILD.gn's libpng_sources has no sources list");
  const d = /\n  defines = \[([^\]]*)\]/.exec(body);
  if (!d) throw new Error("[libpng] BUILD.gn's libpng_sources has no defines");
  const after = body.slice(d.index + d[0].length);
  const cpu = after.indexOf("\n  if (current_cpu == \"x86\" || current_cpu == \"x64\") {");
  const plain = (cpu < 0 ? after : after.slice(0, cpu)).replace(/\n  cflags = \[\]/, "");
  if (cpu < 0 || /sources \+=|defines \+=/.test(plain))
    throw new Error("[libpng] BUILD.gn's libpng_sources no longer puts every added source and define behind a CPU arm");
  return { sources: [...list[1].matchAll(/"([^"]+\.c)"/g)].map((x) => x[1]),
           defines: [...d[1].matchAll(/"([^"]+)"/g)].map((x) => x[1]) };
}

function treeId(target, z) {
  return createHash("sha256").update(readFileSync(SELF)).update("\0" + z.name + "\0" + followedChromium() + "\0" +
                                                                 target.name)
    .update(toolIdentity(target.name + " cc", target.cc, ["-v"], /clang version/, target.flags, target.unroot))
    .update(toolIdentity(target.name + " ar", target.ar, ["--version"], /LLVM/, [], target.unroot))
    .digest("hex").slice(0, 32);
}

/* The stored tree for `target` (engine/icu.mjs's target shape): its include directory (png.h and its two
   configuration headers), zlib's include directory, which the PNG reader inflates an iCCP chunk through, and the
   archives, libpng's then zlib's. Built first on a miss. */
export function libpng(store, target) {
  const z = zlib(store, target), id = treeId(target, z), name = "libpng-" + id;
  const answer = (home) => ({ include: join(home, "include"), zlibInclude: z.include,
                              libs: [join(home, "lib", "libpng.a"), ...z.libs],
                              version: JSON.parse(readFileSync(join(home, "version.json"), "utf8")) });
  const hit = store.pinTree(name);
  if (hit) { console.log("[libpng] " + target.name + " " + id + " (stored) -> " + hit); return answer(hit); }

  const work = join(dirname(store.dir), "libpng-work-" + id + "." + process.pid), src = join(work, "src");
  rmSync(work, { recursive: true, force: true });
  mkdirSync(work, { recursive: true });
  const got = chromiumDir(PATH, TREE, src);
  console.log("[libpng] building " + target.name + " " + id + " from " + PATH + " tree " + TREE + " (Chromium " + got.tag + ")");
  const ver = /^#define PNG_LIBPNG_VER_STRING "([^"]+)"$/m.exec(readFileSync(join(src, "png.h"), "utf8"));
  if (!ver || ver[1] !== VERSION) throw new Error("[libpng] png.h is libpng " + (ver && ver[1]) + ", pinned " + VERSION);
  const cfg = chromiumConfig(readFileSync(join(src, "BUILD.gn"), "utf8"));

  const objs = join(work, "obj"), tmp = store.tmp("libpng");
  mkdirSync(objs, { recursive: true });
  mkdirSync(join(tmp, "lib"), { recursive: true });
  const out = cfg.sources.map((s, i) => join(objs, i + "-" + basename(s).replace(/\.c$/, ".o")));
  cfg.sources.forEach((s, i) => must(run(target.cc, [...target.flags, ...CFLAGS, ...cfg.defines.map((d) => "-D" + d),
                                                     "-I", src, "-I", z.include, "-c", join(src, s), "-o", out[i]]),
                                     "cc " + s));
  must(run(target.ar, ["rcs", join(tmp, "lib", "libpng.a"), ...out]), "ar libpng");
  mkdirSync(join(tmp, "include"), { recursive: true });
  for (const h of HEADERS) cpSync(join(src, h), join(tmp, "include", h));
  writeFileSync(join(tmp, "version.json"),
                JSON.stringify({ libpng: VERSION, chromium: got.tag, tree: TREE, zlib: z.name,
                                 sources: cfg.sources.length }) + "\n");
  const pin = store.publishTree(tmp, name);
  rmSync(work, { recursive: true, force: true });
  console.log("[libpng] " + target.name + " " + id + " -> " + pin);
  return answer(pin);
}
