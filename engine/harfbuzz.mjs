/* HarfBuzz, the text shaper the followed Chromium shapes with, built from pinned sources into the object store.
 *
 * The pin is the harfbuzz commit the DEPS of tools/followed_chromium.json's Chromium names (`harfbuzz_revision`),
 * fetched by git and checked by its commit id; a build reads that DEPS again and refuses a pin it does not name.
 * The sources and defines are those of Chromium's own third_party/harfbuzz/BUILD.gn at the same tag, read from it
 * at build time, less its two Rust backends (HAVE_FONTATIONS, the enable_harfrust arm's HAVE_HARFRUST, and
 * hb-harfrust.cc), which this build does not compile; HarfBuzz's own OpenType shaper is the one Chromium runs. It also leaves out HB_NO_DRAW:
 * Chromium draws glyphs with Skia's scaler, which this engine does not carry, so HarfBuzz's draw API
 * (hb_font_draw_glyph over 'glyf', 'CFF ' and 'CFF2') is the engine's one outline reader. For the same reason it
 * compiles hb-outline.cc, which Chromium's list leaves out with the draw API, and leaves out HB_NO_OUTLINE: its
 * synthetic embolden is a port of FreeType's FT_Outline_EmboldenXY, Chrome's synthetic bold on Linux
 * (core/fonts/glyph_outline.h). HAVE_ICU and HB_NO_UCD make
 * ICU the Unicode data HarfBuzz reads, as in Chromium, so every unit is compiled against the pinned ICU tree
 * (engine/icu.mjs) and the archive links before it. The result is the tree `harfbuzz-<32 hex>`, named by a hash of
 * this file (which holds every pin), the followed version, the ICU tree, the target and its compiler. */

import { spawn, spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { cpSync, mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { availableParallelism } from "node:os";
import { basename, dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { ICU_CONFIG_DEFINES } from "./icu.mjs";
import { toolIdentity } from "./obj_store.mjs";

const SELF = fileURLToPath(import.meta.url);
const ENGINE = dirname(SELF);
const REPO = "https://chromium.googlesource.com/external/github.com/harfbuzz/harfbuzz.git";
const COMMIT = "316e8022228475d7cf35c2b08f6acd5ebf93da57";
const HB_VERSION = "15.1.0";
const DEPS_URL = (tag) => "https://chromium.googlesource.com/chromium/src/+/refs/tags/" + tag + "/DEPS?format=TEXT";
const GN_URL = (tag) => "https://chromium.googlesource.com/chromium/src/+/refs/tags/" + tag +
                        "/third_party/harfbuzz/BUILD.gn?format=TEXT";
/* What this build leaves out of Chromium's configuration: the Rust components, and HB_NO_DRAW (see above). */
const RUST_DEFINES = ["HAVE_FONTATIONS"];
const DRAW_DEFINES = ["HB_NO_DRAW"];
const RUST_SOURCES = ["src/src/hb-harfrust.cc"];
/* What this build adds to Chromium's sources: the outline the draw API's synthetic embolden runs on. */
const OUTLINE_SOURCES = ["src/src/hb-outline.cc"];
/* Chromium compiles HarfBuzz with no exceptions and no RTTI, optimized for speed. */
const CXXFLAGS = ["-std=c++20", "-O2", "-fno-exceptions", "-fno-rtti", "-w"];

const run = (cmd, args, opts) => spawnSync(cmd, args, { encoding: "utf8", maxBuffer: 1 << 28, ...opts });
function must(r, what) {
  if (r.status !== 0)
    throw new Error("[harfbuzz] " + what + " failed (rc=" + r.status + (r.error ? ", " + r.error.message : "") +
                    ")\n" + (r.stderr || "").slice(-4000));
  return r.stdout || "";
}
const followed = () => JSON.parse(readFileSync(join(ENGINE, "..", "tools", "followed_chromium.json"), "utf8")).fullVersion;
const gitiles = (url, what) => Buffer.from(must(run("curl", ["-fsSL", "--retry", "3", url]), "curl " + what), "base64")
  .toString("utf8");

/* The harfbuzz commit the followed Chromium's DEPS names as `harfbuzz_revision`. */
function depsCommit(tag) {
  const m = /'harfbuzz_revision':\s*'([0-9a-f]{40})'/.exec(gitiles(DEPS_URL(tag), "DEPS " + tag));
  if (!m) throw new Error("[harfbuzz] the DEPS of Chromium " + tag + " pins no harfbuzz_revision");
  return m[1];
}

/* Chromium's component("harfbuzz"): the `.cc` members of its `sources` list and its `defines`, with
   HAVE_PTHREAD where BUILD.gn adds it (not Windows, not macOS). */
function chromiumConfig(tag) {
  const gn = gitiles(GN_URL(tag), "third_party/harfbuzz/BUILD.gn " + tag);
  const comp = gn.indexOf('component("harfbuzz") {', gn.indexOf("} else {"));
  const list = (name) => {
    const m = new RegExp("\\n    " + name + " = \\[([^\\]]*)\\]").exec(gn.slice(comp));
    if (!m) throw new Error("[harfbuzz] BUILD.gn's component(\"harfbuzz\") has no " + name + " list");
    return [...m[1].matchAll(/"([^"]+)"/g)].map((x) => x[1]);
  };
  if (comp < 0) throw new Error("[harfbuzz] BUILD.gn has no bundled component(\"harfbuzz\")");
  const sources = list("sources").filter((s) => s.endsWith(".cc"));
  const defines = list("defines");
  if (!/defines \+= \[ "HAVE_PTHREAD" \]/.test(gn)) throw new Error("[harfbuzz] BUILD.gn no longer adds HAVE_PTHREAD");
  if (defines.includes("HAVE_HARFRUST") || !/if \(enable_harfrust\) \{\s*defines \+= \[ "HAVE_HARFRUST" \]/.test(gn))
    throw new Error("[harfbuzz] BUILD.gn no longer defines HAVE_HARFRUST under enable_harfrust alone");
  for (const d of RUST_DEFINES) if (!defines.includes(d)) throw new Error("[harfbuzz] BUILD.gn no longer defines " + d);
  for (const d of DRAW_DEFINES) if (!defines.includes(d)) throw new Error("[harfbuzz] BUILD.gn no longer defines " + d);
  for (const s of RUST_SOURCES) if (!sources.includes(s)) throw new Error("[harfbuzz] BUILD.gn no longer lists " + s);
  if (!sources.includes("src/src/hb-draw.cc")) throw new Error("[harfbuzz] BUILD.gn no longer compiles hb-draw.cc");
  if (sources.includes("src/src/hb-outline.cc")) throw new Error("[harfbuzz] BUILD.gn now compiles hb-outline.cc");
  const left = [...RUST_DEFINES, ...DRAW_DEFINES];
  return { sources: [...sources.filter((s) => !RUST_SOURCES.includes(s)), ...OUTLINE_SOURCES],
           defines: defines.filter((d) => !left.includes(d)) };
}

function gitCommit(url, commit, dir) {
  rmSync(dir, { recursive: true, force: true });
  must(run("git", ["init", "-q", dir]), "git init " + dir);
  must(run("git", ["-C", dir, "fetch", "-q", "--depth", "1", url, commit]), "git fetch " + url + " " + commit);
  const got = must(run("git", ["-C", dir, "rev-parse", "FETCH_HEAD^{commit}"]), "git rev-parse").trim();
  if (got !== commit) throw new Error("[harfbuzz] " + url + " answered " + got + " for commit " + commit);
  must(run("git", ["-C", dir, "checkout", "-q", "--detach", commit]), "git checkout " + commit);
}

/* Runs `jobs` (argv arrays) at most `width` at a time; the first failure is fatal once the running ones end. */
function pool(jobs, width, cwd) {
  return new Promise((done, fail) => {
    let next = 0, live = 0, err = null;
    const start = () => {
      if (err && live === 0) return fail(err);
      if (next === jobs.length && live === 0) return done();
      while (!err && live < width && next < jobs.length) {
        const [cmd, ...args] = jobs[next++];
        live++;
        let out = "";
        const p = spawn(cmd, args, { cwd, stdio: ["ignore", "pipe", "pipe"] });
        p.stdout.on("data", (d) => { out += d; });
        p.stderr.on("data", (d) => { out += d; });
        p.on("close", (code) => {
          live--;
          if (code !== 0 && !err) err = new Error("[harfbuzz] " + cmd + " " + args.join(" ") + " exited " + code + "\n" + out);
          start();
        });
      }
    };
    start();
  });
}

function treeId(target, icuTree) {
  return createHash("sha256").update(readFileSync(SELF)).update("\0" + followed() + "\0" + target.name)
    .update("\0" + basename(dirname(icuTree.include)))
    .update(toolIdentity(target.name + " c++", target.cxx, ["-v"], /clang version/, target.flags, target.unroot))
    .update(toolIdentity(target.name + " ar", target.ar, ["--version"], /LLVM/, [], target.unroot))
    .digest("hex").slice(0, 32);
}

/* The stored tree for `target` (engine/icu.mjs's target shape) over the ICU tree `icuTree` that icu() answered:
   its include directory (HarfBuzz's public headers under harfbuzz/) and its archive. Built first on a miss. */
export async function harfbuzz(store, target, icuTree) {
  const id = treeId(target, icuTree), name = "harfbuzz-" + id;
  const answer = (home) => ({ include: join(home, "include"), libs: [join(home, "lib", "libharfbuzz.a")],
                              version: JSON.parse(readFileSync(join(home, "version.json"), "utf8")) });
  const hit = store.pinTree(name);
  if (hit) { console.log("[harfbuzz] " + target.name + " " + id + " (stored) -> " + hit); return answer(hit); }

  const tag = followed(), pinned = depsCommit(tag);
  if (pinned !== COMMIT)
    throw new Error("[harfbuzz] Chromium " + tag + " pins harfbuzz_revision at " + pinned + "; this file pins " + COMMIT);
  const cfg = chromiumConfig(tag);
  const work = join(dirname(store.dir), "harfbuzz-work-" + id + "." + process.pid);
  rmSync(work, { recursive: true, force: true });
  mkdirSync(work, { recursive: true });
  console.log("[harfbuzz] building " + target.name + " " + id + " from " + COMMIT + " (Chromium " + tag + ") in " + work);
  const src = join(work, "src");
  gitCommit(REPO, COMMIT, src);
  const ver = /^#define HB_VERSION_STRING "([^"]+)"$/m.exec(readFileSync(join(src, "src", "hb-version.h"), "utf8"));
  if (!ver || ver[1] !== HB_VERSION) throw new Error("[harfbuzz] " + COMMIT + " is HarfBuzz " + (ver && ver[1]) + ", pinned " + HB_VERSION);

  /* The wasm64 instance is one thread, which HarfBuzz states as HB_NO_MT; a native build has pthreads. */
  const defines = [...cfg.defines, ...ICU_CONFIG_DEFINES, target.name === "wasm64" ? "HB_NO_MT" : "HAVE_PTHREAD"];
  const flags = [...target.flags, ...CXXFLAGS, ...defines.map((d) => "-D" + d), "-isystem", icuTree.include,
                 "-I", join(src, "src")];
  const objs = join(work, "obj"), tmp = store.tmp("harfbuzz");
  mkdirSync(objs, { recursive: true });
  mkdirSync(join(tmp, "lib"), { recursive: true });
  const width = Math.max(1, availableParallelism() - 1);
  const out = cfg.sources.map((s, i) => join(objs, i + "-" + basename(s).replace(/\.cc$/, ".o")));
  console.log("[harfbuzz] " + cfg.sources.length + " sources, " + width + " at a time");
  await pool(cfg.sources.map((s, i) => [target.cxx, ...flags, "-c", join(src, s.replace(/^src\//, "")), "-o", out[i]]),
             width, work);
  must(run(target.ar, ["rcs", join(tmp, "lib", "libharfbuzz.a"), ...out]), "ar libharfbuzz");
  /* HarfBuzz's public headers are its `src/*.h` (its internal ones are `.hh`), read as <harfbuzz/hb.h>. */
  mkdirSync(join(tmp, "include", "harfbuzz"), { recursive: true });
  for (const h of readdirSync(join(src, "src")).filter((f) => f.endsWith(".h")))
    cpSync(join(src, "src", h), join(tmp, "include", "harfbuzz", h));
  writeFileSync(join(tmp, "version.json"),
                JSON.stringify({ harfbuzz: HB_VERSION, chromium: tag, commit: COMMIT, defines, sources: cfg.sources.length }) + "\n");
  const pin = store.publishTree(tmp, name);
  rmSync(work, { recursive: true, force: true });
  console.log("[harfbuzz] " + target.name + " " + id + " -> " + pin);
  return answer(pin);
}
