/* Wuffs, the memory-safe codec library the followed Chromium decodes GIF with, built from pinned sources into
 * the object store.
 *
 * The pin is the wuffs-mirror-release-c commit the DEPS of engine/followed_chromium.json's Chromium names
 * (`wuffs_revision`, cloned from Skia's mirror as Chromium's DEPS clones it), fetched by git and checked by its
 * commit id; a build reads that DEPS again and refuses a pin it does not name. Wuffs ships as one generated C
 * file per version, its own documented distribution ("single file C library", release/c/README.md), and the
 * file this build compiles is also checked by the SHA-256 the mirror's sync.txt manifest records for it.
 * Chromium compiles release/c/wuffs-v0.3.c with only the GIF modules; this build compiles wuffs-v0.4.c of the
 * same commit, which adds the JPEG and WebP decoders the engine's image pipeline also needs, with the module
 * list below. The tree `wuffs-<32 hex>` holds `include/wuffs.h` (the module list, then the release file's
 * declarations), the release file itself and `lib/libwuffs.a`, named by a hash of this file (every pin), the
 * followed version, the target and its compiler. */

import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { copyFileSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { toolIdentity } from "./obj_store.mjs";

const SELF = fileURLToPath(import.meta.url);
const ENGINE = dirname(SELF);
const REPO = "https://skia.googlesource.com/external/github.com/google/wuffs-mirror-release-c.git";
const COMMIT = "7411f488fe2e2c205c3d3b3d28638b7356522930";
const RELEASE = "release/c/wuffs-v0.4.c";
const RELEASE_SHA256 = "1f8039ef82911604c063f6ac2ed57254bdb17d742aebdeae06356530d4a0fde7";
const VERSION_STRING = "0.4.0-alpha.10+3966.20260623";
const DEPS_URL = (tag) => "https://chromium.googlesource.com/chromium/src/+/refs/tags/" + tag + "/DEPS?format=TEXT";

/* The modules compiled, which is every decoder of a format Chromium's image pipeline decodes and Wuffs speaks
   (PNG, GIF, JPEG, WebP lossless and lossy, BMP) with what each depends on, and the two checksums the engine's
   own compression formats use. A consumer and the archive read the one list through include/wuffs.h. */
const MODULES = ["BASE", "ADLER32", "CRC32", "DEFLATE", "ZLIB", "LZW", "PNG", "GIF", "JPEG", "VP8", "WEBP", "BMP"];
/* Chromium's BUILD.gn compiles Wuffs at its default optimization with no extra defines beyond the module list;
   -O2 is that default here, for both targets. */
const CFLAGS = ["-std=c11", "-O2", "-Wno-unused-function"];

const run = (cmd, args, opts) => spawnSync(cmd, args, { encoding: "utf8", maxBuffer: 1 << 28, ...opts });
function must(r, what) {
  if (r.status !== 0)
    throw new Error("[wuffs] " + what + " failed (rc=" + r.status + (r.error ? ", " + r.error.message : "") + ")\n" +
                    (r.stderr || "").slice(-4000));
  return r.stdout || "";
}
const sha256 = (file) => createHash("sha256").update(readFileSync(file)).digest("hex");
const followed = () => JSON.parse(readFileSync(join(ENGINE, "followed_chromium.json"), "utf8")).fullVersion;

/* The wuffs-mirror-release-c commit the followed Chromium's DEPS names as `wuffs_revision`. */
function depsWuffsCommit(tag) {
  const text = Buffer.from(must(run("curl", ["-fsSL", "--retry", "3", DEPS_URL(tag)]), "curl DEPS " + tag), "base64")
    .toString("utf8");
  const m = /'wuffs_revision':\s*'([0-9a-f]{40})'/.exec(text);
  if (!m) throw new Error("[wuffs] the DEPS of Chromium " + tag + " pins no wuffs_revision");
  if (!text.includes("/external/github.com/google/wuffs-mirror-release-c.git' + '@' +  Var('wuffs_revision')"))
    throw new Error("[wuffs] the DEPS of Chromium " + tag + " no longer clones wuffs-mirror-release-c at wuffs_revision");
  return m[1];
}

/* One commit of `url` into a fresh repository at `dir`, checked out; refuses a fetch whose object is not
   `commit`. git computes every object's id from its bytes as it indexes the pack. */
function gitCommit(url, commit, dir) {
  rmSync(dir, { recursive: true, force: true });
  must(run("git", ["init", "-q", dir]), "git init " + dir);
  must(run("git", ["-C", dir, "fetch", "-q", "--depth", "1", url, commit]), "git fetch " + url + " " + commit);
  const got = must(run("git", ["-C", dir, "rev-parse", "FETCH_HEAD^{commit}"]), "git rev-parse").trim();
  if (got !== commit) throw new Error("[wuffs] " + url + " answered " + got + " for commit " + commit);
  must(run("git", ["-C", dir, "checkout", "-q", "--detach", commit]), "git checkout " + commit);
}

function treeId(target) {
  return createHash("sha256").update(readFileSync(SELF)).update("\0" + followed() + "\0" + target.name)
    .update(toolIdentity(target.name + " cc", target.cc, ["-v"], /clang version/, target.flags, target.unroot))
    .update(toolIdentity(target.name + " ar", target.ar, ["--version"], /LLVM/, [], target.unroot))
    .digest("hex").slice(0, 32);
}

/* The stored tree for `target` ({ name, cc, ar, flags, unroot }, engine/icu.mjs's target shape): its include
   directory and its archive. Built first on a miss. */
export function wuffs(store, target) {
  const id = treeId(target), name = "wuffs-" + id;
  const answer = (home) => ({ include: join(home, "include"), libs: [join(home, "lib", "libwuffs.a")],
                              version: JSON.parse(readFileSync(join(home, "version.json"), "utf8")) });
  const hit = store.pinTree(name);
  if (hit) { console.log("[wuffs] " + target.name + " " + id + " (stored) -> " + hit); return answer(hit); }

  const tag = followed(), pinned = depsWuffsCommit(tag);
  if (pinned !== COMMIT)
    throw new Error("[wuffs] Chromium " + tag + " pins wuffs_revision at " + pinned + "; this file pins " + COMMIT);
  const work = join(dirname(store.dir), "wuffs-work-" + id);
  rmSync(work, { recursive: true, force: true });
  mkdirSync(work, { recursive: true });
  console.log("[wuffs] building " + target.name + " " + id + " from " + COMMIT + " (Chromium " + tag + ") in " + work);
  const src = join(work, "src");
  gitCommit(REPO, COMMIT, src);
  const got = sha256(join(src, RELEASE));
  if (got !== RELEASE_SHA256) throw new Error("[wuffs] " + RELEASE + " hashes " + got + ", pinned " + RELEASE_SHA256);
  const ver = /^#define WUFFS_VERSION_STRING "([^"]+)"$/m.exec(readFileSync(join(src, RELEASE), "utf8"));
  if (!ver || ver[1] !== VERSION_STRING)
    throw new Error("[wuffs] " + RELEASE + " is Wuffs " + (ver && ver[1]) + ", pinned " + VERSION_STRING);

  const tmp = store.tmp("wuffs");
  mkdirSync(join(tmp, "include"), { recursive: true });
  mkdirSync(join(tmp, "lib"), { recursive: true });
  copyFileSync(join(src, RELEASE), join(tmp, "include", "wuffs-v0.4.c"));
  /* The release file's own configuration protocol: WUFFS_CONFIG__MODULES selects the listed modules, and
     WUFFS_IMPLEMENTATION (defined only by the archive's unit) turns its declarations into definitions. */
  writeFileSync(join(tmp, "include", "wuffs.h"),
                "#ifndef APICLIENT_WUFFS_H\n#define APICLIENT_WUFFS_H\n#define WUFFS_CONFIG__MODULES\n" +
                MODULES.map((m) => "#define WUFFS_CONFIG__MODULE__" + m + "\n").join("") +
                "#include \"wuffs-v0.4.c\"\n#endif\n");
  const unit = join(work, "wuffs_impl.c");
  writeFileSync(unit, "#define WUFFS_IMPLEMENTATION\n#include \"wuffs.h\"\n");
  const obj = join(work, "wuffs.o");
  must(run(target.cc, [...target.flags, ...CFLAGS, "-I", join(tmp, "include"), "-c", unit, "-o", obj]), "cc " + unit);
  must(run(target.ar, ["rcs", join(tmp, "lib", "libwuffs.a"), obj]), "ar libwuffs");
  writeFileSync(join(tmp, "version.json"),
                JSON.stringify({ wuffs: VERSION_STRING, chromium: tag, commit: COMMIT, release: RELEASE,
                                 releaseSha256: got, modules: MODULES }) + "\n");
  const pin = store.publishTree(tmp, name);
  rmSync(work, { recursive: true, force: true });
  console.log("[wuffs] " + target.name + " " + id + " -> " + pin);
  return answer(pin);
}
