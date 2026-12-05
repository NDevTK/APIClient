/* libjpeg-turbo, the JPEG decoder the followed Chromium decodes JPEG with (Blink's JPEGImageDecoder), built from
 * pinned sources into the object store.
 *
 * The pin is the commit of Chromium's libjpeg-turbo repository (chromium/deps/libjpeg_turbo, libjpeg-turbo 3.1.0
 * with Chromium's configuration headers) that the DEPS of engine/followed_chromium.json's Chromium clones into
 * src/third_party/libjpeg_turbo, fetched by git and checked by its commit id; a build reads that DEPS again and
 * refuses a pin it does not name. The sources and defines are those of the repository's own BUILD.gn at that
 * commit, read from the clone: the libjpeg, libjpeg12 and libjpeg16 libraries, each list of sources compiled with
 * its library's defines (the 12- and 16-bit sets give the precision-specific symbols libjpeg's 8-bit entry points
 * dispatch to) and libjpeg_config's MANGLE_JPEG_NAMES, which a consumer takes through include/libjpeg_turbo.h.
 * Both targets take BUILD.gn's arm for a CPU with no SIMD, the one the shipped wasm64 engine is, so the native
 * vehicle runs the same code: no WITH_SIMD and no USE_CLZ_INTRINSIC, which only the encoder reads. The encoder's
 * sources are in libjpeg_sources and compiled with it. The result is the tree `libjpeg-turbo-<32 hex>`, named by
 * a hash of this file (which holds the pin), the followed version, the target and its compiler. */

import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { cpSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { basename, dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { toolIdentity } from "./obj_store.mjs";

const SELF = fileURLToPath(import.meta.url);
const ENGINE = dirname(SELF);
const REPO = "https://chromium.googlesource.com/chromium/deps/libjpeg_turbo.git";
const COMMIT = "640f254ad0fa03f6b1f29f89b7dd9366f2f6e533";
const VERSION = "3.1.0";
const DEPS_URL = (tag) => "https://chromium.googlesource.com/chromium/src/+/refs/tags/" + tag + "/DEPS?format=TEXT";
/* BUILD.gn's libraries, each with the source list it compiles. */
const LIBRARIES = { libjpeg: "libjpeg_sources", libjpeg12: "libjpeg12_sources", libjpeg16: "libjpeg16_sources" };
/* libjpeg_headers' public headers, and jerror.h, whose message codes the consumer reads. */
const HEADERS = ["jconfig.h", "jmorecfg.h", "jpeglib.h", "jpeglibmangler.h", "jerror.h"];
const CFLAGS = ["-std=c11", "-O2", "-w"];

const run = (cmd, args, opts) => spawnSync(cmd, args, { encoding: "utf8", maxBuffer: 1 << 28, ...opts });
function must(r, what) {
  if (r.status !== 0)
    throw new Error("[libjpeg_turbo] " + what + " failed (rc=" + r.status + (r.error ? ", " + r.error.message : "") +
                    ")\n" + (r.stderr || "").slice(-4000));
  return r.stdout || "";
}
const followed = () => JSON.parse(readFileSync(join(ENGINE, "followed_chromium.json"), "utf8")).fullVersion;

/* The libjpeg_turbo commit the followed Chromium's DEPS clones into src/third_party/libjpeg_turbo. */
function depsCommit(tag) {
  const deps = Buffer.from(must(run("curl", ["-fsSL", "--retry", "3", DEPS_URL(tag)]), "curl DEPS " + tag), "base64")
    .toString("utf8");
  const m = /'src\/third_party\/libjpeg_turbo':\s*\n\s*Var\('chromium_git'\) \+ '\/chromium\/deps\/libjpeg_turbo\.git' \+ '@' \+ '([0-9a-f]{40})'/
    .exec(deps);
  if (!m) throw new Error("[libjpeg_turbo] the DEPS of Chromium " + tag + " clones no chromium/deps/libjpeg_turbo.git at a commit");
  return m[1];
}

/* BUILD.gn's sources and defines: a `name = [ ... ]` or `name = other + [ ... ]` list, resolved, and each
   library's `defines`, with the checks that the SIMD and CLZ defines sit where this file's reading of them says. */
function chromiumConfig(gn) {
  const list = (name) => {
    const m = new RegExp("\\n" + name + " = (?:([a-z0-9_]+) \\+\\s*)?\\[([^\\]]*)\\]").exec(gn);
    if (!m) throw new Error("[libjpeg_turbo] BUILD.gn has no list " + name);
    return [...(m[1] ? list(m[1]) : []), ...[...m[2].matchAll(/"([^"]+\.c)"/g)].map((x) => x[1])];
  };
  const block = (head) => {
    const at = gn.indexOf(head);
    if (at < 0) throw new Error("[libjpeg_turbo] BUILD.gn has no " + head);
    return gn.slice(at, gn.indexOf("\n}\n", at));
  };
  const config = block('config("libjpeg_config") {');
  if (!/defines = \[ "MANGLE_JPEG_NAMES" \]/.test(config) || !/include_dirs = \[ "src" \]/.test(config))
    throw new Error("[libjpeg_turbo] BUILD.gn's libjpeg_config no longer mangles names over src/ alone");
  if (!/\} else if \(current_cpu == "x86" \|\| current_cpu == "x64"\) \{\n    defines = \[ "WITH_SIMD" \]/
         .test(block('config("libjpeg_simd_config") {')))
    throw new Error("[libjpeg_turbo] BUILD.gn's libjpeg_simd_config no longer defines WITH_SIMD for x86 alone");
  const units = [];
  for (const [lib, sources] of Object.entries(LIBRARIES)) {
    const body = block('static_library("' + lib + '") {');
    if (!body.includes("sources = " + sources + "\n"))
      throw new Error("[libjpeg_turbo] BUILD.gn's " + lib + " no longer compiles " + sources);
    const d = /\n  defines = \[([^\]]*)\]/.exec(body);
    if (!d) throw new Error("[libjpeg_turbo] BUILD.gn's " + lib + " has no defines");
    const defines = [...d[1].matchAll(/"([^"]+)"/g)].map((x) => x[1]);
    if (lib === "libjpeg" && !/if \(current_cpu == "x86" \|\| current_cpu == "x64"\) \{[^}]*"USE_CLZ_INTRINSIC"/.test(body))
      throw new Error("[libjpeg_turbo] BUILD.gn's libjpeg no longer adds USE_CLZ_INTRINSIC for x86 alone");
    for (const src of list(sources)) units.push({ lib, src, defines: [...defines, "MANGLE_JPEG_NAMES"] });
  }
  return { units };
}

function gitCommit(url, commit, dir) {
  rmSync(dir, { recursive: true, force: true });
  must(run("git", ["init", "-q", dir]), "git init " + dir);
  must(run("git", ["-C", dir, "fetch", "-q", "--depth", "1", url, commit]), "git fetch " + url + " " + commit);
  const got = must(run("git", ["-C", dir, "rev-parse", "FETCH_HEAD^{commit}"]), "git rev-parse").trim();
  if (got !== commit) throw new Error("[libjpeg_turbo] " + url + " answered " + got + " for commit " + commit);
  must(run("git", ["-C", dir, "checkout", "-q", "--detach", commit]), "git checkout " + commit);
}

function treeId(target) {
  return createHash("sha256").update(readFileSync(SELF)).update("\0" + followed() + "\0" + target.name)
    .update(toolIdentity(target.name + " cc", target.cc, ["-v"], /clang version/, target.flags, target.unroot))
    .update(toolIdentity(target.name + " ar", target.ar, ["--version"], /LLVM/, [], target.unroot))
    .digest("hex").slice(0, 32);
}

/* The stored tree for `target` (engine/icu.mjs's target shape): its include directory (include/libjpeg_turbo.h
   and the headers it reads) and its archive. Built first on a miss. */
export function libjpegTurbo(store, target) {
  const id = treeId(target), name = "libjpeg-turbo-" + id;
  const answer = (home) => ({ include: join(home, "include"), libs: [join(home, "lib", "libjpeg_turbo.a")],
                              version: JSON.parse(readFileSync(join(home, "version.json"), "utf8")) });
  const hit = store.pinTree(name);
  if (hit) { console.log("[libjpeg_turbo] " + target.name + " " + id + " (stored) -> " + hit); return answer(hit); }

  const tag = followed(), pinned = depsCommit(tag);
  if (pinned !== COMMIT)
    throw new Error("[libjpeg_turbo] Chromium " + tag + " pins libjpeg_turbo at " + pinned + "; this file pins " + COMMIT);
  const work = join(dirname(store.dir), "libjpeg-turbo-work-" + id + "." + process.pid);
  rmSync(work, { recursive: true, force: true });
  mkdirSync(work, { recursive: true });
  console.log("[libjpeg_turbo] building " + target.name + " " + id + " from " + COMMIT + " (Chromium " + tag + ") in " + work);
  const src = join(work, "src");
  gitCommit(REPO, COMMIT, src);
  const ver = /^#define LIBJPEG_TURBO_VERSION  ([0-9.]+)$/m.exec(readFileSync(join(src, "src", "jconfig.h"), "utf8"));
  if (!ver || ver[1] !== VERSION)
    throw new Error("[libjpeg_turbo] src/jconfig.h is libjpeg-turbo " + (ver && ver[1]) + ", pinned " + VERSION);
  const cfg = chromiumConfig(readFileSync(join(src, "BUILD.gn"), "utf8"));

  const objs = join(work, "obj"), tmp = store.tmp("libjpeg-turbo");
  mkdirSync(objs, { recursive: true });
  mkdirSync(join(tmp, "lib"), { recursive: true });
  const out = cfg.units.map((u, i) => join(objs, i + "-" + u.lib + "-" + basename(u.src).replace(/\.c$/, ".o")));
  console.log("[libjpeg_turbo] " + cfg.units.length + " sources");
  cfg.units.forEach((u, i) => {
    const file = join(src, u.src);
    must(run(target.cc, [...target.flags, ...CFLAGS, ...u.defines.map((d) => "-D" + d), "-I", join(src, "src"),
                         "-c", file, "-o", out[i]]), "cc " + file);
  });
  must(run(target.ar, ["rcs", join(tmp, "lib", "libjpeg_turbo.a"), ...out]), "ar libjpeg_turbo");
  mkdirSync(join(tmp, "include"), { recursive: true });
  for (const h of HEADERS) cpSync(join(src, "src", h), join(tmp, "include", h));
  /* jpeglib.h's documented requirement is that its includer has stdio.h and stddef.h first. */
  writeFileSync(join(tmp, "include", "libjpeg_turbo.h"),
                "#ifndef APICLIENT_LIBJPEG_TURBO_H\n#define APICLIENT_LIBJPEG_TURBO_H\n#define MANGLE_JPEG_NAMES\n" +
                "#include <stddef.h>\n#include <stdio.h>\n#include \"jpeglib.h\"\n#include \"jerror.h\"\n#endif\n");
  writeFileSync(join(tmp, "version.json"),
                JSON.stringify({ libjpegTurbo: VERSION, chromium: tag, commit: COMMIT, sources: cfg.units.length }) + "\n");
  const pin = store.publishTree(tmp, name);
  rmSync(work, { recursive: true, force: true });
  console.log("[libjpeg_turbo] " + target.name + " " + id + " -> " + pin);
  return answer(pin);
}
