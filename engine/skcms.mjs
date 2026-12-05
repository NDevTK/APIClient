/* skcms, the colour management library the image decoder converts an embedded colour profile to sRGB with
 * (core/image/color_profile.h), built into the object store from the copy the followed Chromium compiles: Skia's
 * modules/skcms at the skia_revision of engine/followed_chromium.json's DEPS.
 *
 * The pin is that directory's git tree id at that Skia commit (engine/chromium_dir.mjs checks it against the
 * commit's listing and against the bytes fetched); a build reads the DEPS again and refuses a Skia commit it does
 * not name. The sources are Chromium's skia/BUILD.gn skcms target: skcms.gni's skcms_public and
 * skcms_TransformBaseline .cc files with SKCMS_IMPLEMENTATION, compiled as C++. That target adds the AVX2 and
 * AVX-512 transforms on x64 only; both targets here take the baseline arm the wasm64 engine is, with
 * SKCMS_DISABLE_HSW and SKCMS_DISABLE_SKX, so the native vehicle runs the code that ships. The result is the tree
 * `skcms-<32 hex>`, named by a hash of this file (which holds the pin), the followed version, the target and its
 * compiler. */

import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { cpSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { basename, dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { followedChromium, gitilesDir } from "./chromium_dir.mjs";
import { toolIdentity } from "./obj_store.mjs";

const SELF = fileURLToPath(import.meta.url);
const SKIA = "https://skia.googlesource.com/skia/+";
const SKIA_COMMIT = "29ed1e87a0a50f3d8347e988842d9d59e7573efa";
const PATH = "modules/skcms";
const TREE = "21cdd4d14bb49a40ca286e930a3041ce6008c40d";
const DEPS_URL = (tag) => "https://chromium.googlesource.com/chromium/src/+/refs/tags/" + tag + "/DEPS?format=TEXT";
/* The skcms.gni lists Chromium's skcms_TransformBaseline_and_public compiles. */
const LISTS = ["skcms_public", "skcms_TransformBaseline"];
const DEFINES = ["SKCMS_IMPLEMENTATION=1", "SKCMS_DISABLE_HSW", "SKCMS_DISABLE_SKX"];
const CXXFLAGS = ["-std=c++20", "-O2", "-w"];

const run = (cmd, args, opts) => spawnSync(cmd, args, { encoding: "utf8", maxBuffer: 1 << 28, ...opts });
function must(r, what) {
  if (r.status !== 0)
    throw new Error("[skcms] " + what + " failed (rc=" + r.status + (r.error ? ", " + r.error.message : "") + ")\n" +
                    (r.stderr || "").slice(-4000));
  return r.stdout || "";
}

/* The Skia commit the followed Chromium's DEPS names as skia_revision. */
function depsSkia(tag) {
  const deps = Buffer.from(must(run("curl", ["-fsSL", "--retry", "3", DEPS_URL(tag)]), "curl DEPS " + tag), "base64")
    .toString("utf8");
  const m = /\n\s*'skia_revision':\s*'([0-9a-f]{40})',/.exec(deps);
  if (!m) throw new Error("[skcms] the DEPS of Chromium " + tag + " names no skia_revision");
  return m[1];
}

/* skcms.gni's `.cc` sources of the listed variables, relative to modules/skcms. */
function gniSources(gni) {
  return LISTS.flatMap((name) => {
    const m = new RegExp("\\n" + name + " = \\[([^\\]]*)\\]").exec(gni);
    if (!m) throw new Error("[skcms] skcms.gni has no " + name + " list");
    return [...m[1].matchAll(/"\$_modules\/skcms\/([^"]+\.cc)"/g)].map((x) => x[1]);
  });
}

function treeId(target) {
  return createHash("sha256").update(readFileSync(SELF)).update("\0" + followedChromium() + "\0" + target.name)
    .update(toolIdentity(target.name + " c++", target.cxx, ["-v"], /clang version/, target.flags, target.unroot))
    .update(toolIdentity(target.name + " ar", target.ar, ["--version"], /LLVM/, [], target.unroot))
    .digest("hex").slice(0, 32);
}

/* The stored tree for `target` (engine/icu.mjs's target shape): its include directory (skcms.h and the
   src/skcms_public.h it includes) and its archive. Built first on a miss. */
export function skcms(store, target) {
  const id = treeId(target), name = "skcms-" + id;
  const answer = (home) => ({ include: join(home, "include"), libs: [join(home, "lib", "libskcms.a")],
                              version: JSON.parse(readFileSync(join(home, "version.json"), "utf8")) });
  const hit = store.pinTree(name);
  if (hit) { console.log("[skcms] " + target.name + " " + id + " (stored) -> " + hit); return answer(hit); }

  const tag = followedChromium(), pinned = depsSkia(tag);
  if (pinned !== SKIA_COMMIT)
    throw new Error("[skcms] Chromium " + tag + " pins skia_revision at " + pinned + "; this file pins " + SKIA_COMMIT);
  const work = join(dirname(store.dir), "skcms-work-" + id + "." + process.pid), src = join(work, "src");
  rmSync(work, { recursive: true, force: true });
  mkdirSync(work, { recursive: true });
  gitilesDir(SKIA, SKIA_COMMIT, PATH, TREE, src);
  console.log("[skcms] building " + target.name + " " + id + " from " + PATH + " tree " + TREE + " (Skia " +
              SKIA_COMMIT + ", Chromium " + tag + ")");
  const sources = gniSources(readFileSync(join(src, "skcms.gni"), "utf8"));

  const objs = join(work, "obj"), tmp = store.tmp("skcms");
  mkdirSync(objs, { recursive: true });
  mkdirSync(join(tmp, "lib"), { recursive: true });
  const out = sources.map((s, i) => join(objs, i + "-" + basename(s).replace(/\.cc$/, ".o")));
  sources.forEach((s, i) => must(run(target.cxx, [...target.flags, ...CXXFLAGS, ...DEFINES.map((d) => "-D" + d),
                                                  "-I", src, "-c", join(src, s), "-o", out[i]]), "c++ " + s));
  must(run(target.ar, ["rcs", join(tmp, "lib", "libskcms.a"), ...out]), "ar libskcms");
  mkdirSync(join(tmp, "include", "src"), { recursive: true });
  cpSync(join(src, "skcms.h"), join(tmp, "include", "skcms.h"));
  cpSync(join(src, "src", "skcms_public.h"), join(tmp, "include", "src", "skcms_public.h"));
  writeFileSync(join(tmp, "version.json"),
                JSON.stringify({ skia: SKIA_COMMIT, chromium: tag, tree: TREE, defines: DEFINES,
                                 sources: sources.length }) + "\n");
  const pin = store.publishTree(tmp, name);
  rmSync(work, { recursive: true, force: true });
  console.log("[skcms] " + target.name + " " + id + " -> " + pin);
  return answer(pin);
}
