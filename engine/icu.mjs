/* ICU4C and its data as the followed Chromium ships them, built from pinned sources into the object store.
 *
 * The pin is the third_party/icu commit the DEPS of tools/followed_chromium.json's Chromium names, fetched by
 * git and checked by its commit id; a build reads that DEPS again and refuses a pin it does not name. The
 * libraries are compiled from Chromium's own source lists (sources.gni) with its BUILD.gn's defines, and the
 * data is Chromium's desktop data file (common/icudtl.dat, already filtered by Chromium), linked in as ICU's
 * static entry point because a sandboxed instance has no file to map. The result is the tree `icu-<32 hex>`,
 * named by a hash of this file (which holds every pin), the followed version, the target and its compilers.
 */

import { spawn, spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { cpSync, mkdirSync, readFileSync, rmSync, statSync, writeFileSync } from "node:fs";
import { availableParallelism } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { toolIdentity } from "./obj_store.mjs";

const SELF = fileURLToPath(import.meta.url);
const ENGINE = dirname(SELF);
const REPO = "https://chromium.googlesource.com/chromium/deps/icu.git";
const COMMIT = "d3c612f4414600bd06a68db89944df130b5bc248";
const ICU_VERSION = "78.2";
const DATA = "common/icudtl.dat";
const DATA_SHA256 = "eccdb4c815b98d90dba72c85f156ca3ced5a2625923655f50d8702217951d15c";
const DEPS_URL = (tag) => "https://chromium.googlesource.com/chromium/src/+/refs/tags/" + tag + "/DEPS?format=TEXT";

/* BUILD.gn's icu_config defines, which it makes public: every ICU object and every C++ unit that includes ICU's
   headers is compiled with them (engine/icu_binding.mjs). */
export const ICU_CONFIG_DEFINES = ["U_USING_ICU_NAMESPACE=0", "U_ENABLE_DYLOAD=0", "USE_CHROMIUM_ICU=1",
                                   "U_ENABLE_TRACING=1", "U_ENABLE_RESOURCE_TRACING=0", "U_STATIC_IMPLEMENTATION"];
/* Every ICU object also takes BUILD.gn's icu_code defines, and the per-library ones. UCONFIG_NO_FILE_IO is this
   build's own: the data is the linked entry point and nothing else, so ICU reads no file and no ICU_DATA variable
   of the process, where Chromium's finds the same bytes in a mapped file. */
const DEFINES = [...ICU_CONFIG_DEFINES, "HAVE_DLOPEN=0",
                 "UCONFIG_ONLY_HTML_CONVERSION=1", "UCONFIG_USE_ML_PHRASE_BREAKING=1",
                 "UCONFIG_USE_WINDOWS_LCID_MAPPING_API=0", "U_CHARSET_IS_UTF8=1", "UCONFIG_NO_FILE_IO=1"];
const LIBS = [{ name: "icuuc", list: "icuuc_sources", defines: ["U_COMMON_IMPLEMENTATION", "U_ICUDATAENTRY_IN_COMMON"] },
              { name: "icui18n", list: "icu18n_sources", defines: ["U_I18N_IMPLEMENTATION"] }];
/* ICU uses RTTI (BUILD.gn swaps no_rtti for rtti) and Chromium compiles without exceptions. */
export const ICU_CXXFLAGS = ["-std=c++20", "-O2", "-frtti", "-fno-exceptions", "-Wno-deprecated-declarations",
                  "-Wno-parentheses", "-Wno-unused-function", "-Wno-unused-variable", "-Wno-header-hygiene",
                  "-Wno-ambiguous-reversed-operator"];

const run = (cmd, args, opts) => spawnSync(cmd, args, { encoding: "utf8", maxBuffer: 1 << 28, ...opts });
function must(r, what) {
  if (r.status !== 0)
    throw new Error("[icu] " + what + " failed (rc=" + r.status + (r.error ? ", " + r.error.message : "") + ")\n" +
                    (r.stderr || "").slice(-4000));
  return r.stdout || "";
}
const sha256 = (file) => createHash("sha256").update(readFileSync(file)).digest("hex");
const followed = () => JSON.parse(readFileSync(join(ENGINE, "..", "tools", "followed_chromium.json"), "utf8")).fullVersion;

/* The ICU commit the followed Chromium's DEPS pins `src/third_party/icu` to; gitiles serves DEPS as base64. */
function depsIcuCommit(tag) {
  const text = Buffer.from(must(run("curl", ["-fsSL", "--retry", "3", DEPS_URL(tag)]), "curl DEPS " + tag), "base64")
    .toString("utf8");
  const m = /'src\/third_party\/icu':\s*Var\('chromium_git'\) \+ '\/chromium\/deps\/icu\.git' \+ '@' \+ '([0-9a-f]{40})'/
    .exec(text);
  if (!m) throw new Error("[icu] the DEPS of Chromium " + tag + " pins no src/third_party/icu");
  return m[1];
}

/* One commit of `url` into a fresh repository at `dir`, checked out; refuses a fetch whose object is not
   `commit`. git computes every object's id from its bytes as it indexes the pack. */
function gitCommit(url, commit, dir) {
  rmSync(dir, { recursive: true, force: true });
  must(run("git", ["init", "-q", dir]), "git init " + dir);
  must(run("git", ["-C", dir, "fetch", "-q", "--depth", "1", url, commit]), "git fetch " + url + " " + commit);
  const got = must(run("git", ["-C", dir, "rev-parse", "FETCH_HEAD^{commit}"]), "git rev-parse").trim();
  if (got !== commit) throw new Error("[icu] " + url + " answered " + got + " for commit " + commit);
  must(run("git", ["-C", dir, "checkout", "-q", "--detach", commit]), "git checkout " + commit);
}

/* The `.cpp` members of one `name = [ ... ]` list of sources.gni. */
function gniSources(text, name) {
  const m = new RegExp("^" + name + " = \\[([^\\]]*)\\]", "m").exec(text);
  if (!m) throw new Error("[icu] sources.gni has no list " + name);
  return [...m[1].matchAll(/"([^"]+\.cpp)"/g)].map((x) => x[1]);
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
          if (code !== 0 && !err) err = new Error("[icu] " + cmd + " " + args.join(" ") + " exited " + code + "\n" + out);
          start();
        });
      }
    };
    start();
  });
}

/* The tree's identity: every pin is in this file, so its text stands for them, beside the followed version, the
   target and the tools that compile. */
function treeId(target) {
  return createHash("sha256").update(readFileSync(SELF)).update("\0" + followed() + "\0" + target.name)
    .update(toolIdentity(target.name + " c++", target.cxx, ["-v"], /clang version/, target.flags, target.unroot))
    .update(toolIdentity(target.name + " ar", target.ar, ["--version"], /LLVM/, [], target.unroot))
    .digest("hex").slice(0, 32);
}

/* The stored tree for `target` ({ name, cxx, cc, ar, flags, unroot }: the compilers, the flags every object of
   that target carries, and what makes a tool's version text independent of where the tool is installed): its include directory, its three archives in link order, and the data's identity. Built
   first on a miss. */
export async function icu(store, target) {
  const id = treeId(target), name = "icu-" + id;
  const answer = (home) => ({ include: join(home, "include"),
                              libs: ["libicui18n.a", "libicuuc.a", "libicudata.a"].map((l) => join(home, "lib", l)),
                              version: JSON.parse(readFileSync(join(home, "version.json"), "utf8")) });
  const hit = store.pinTree(name);
  if (hit) { console.log("[icu] " + target.name + " " + id + " (stored) -> " + hit); return answer(hit); }

  const tag = followed(), pinned = depsIcuCommit(tag);
  if (pinned !== COMMIT)
    throw new Error("[icu] Chromium " + tag + " pins third_party/icu at " + pinned + "; this file pins " + COMMIT);
  const work = join(dirname(store.dir), "icu-work-" + id + "." + process.pid);
  rmSync(work, { recursive: true, force: true });
  mkdirSync(work, { recursive: true });
  console.log("[icu] building " + target.name + " " + id + " from " + COMMIT + " (Chromium " + tag + ") in " + work);
  const src = join(work, "src");
  gitCommit(REPO, COMMIT, src);
  const uvernum = readFileSync(join(src, "source", "common", "unicode", "uvernum.h"), "utf8");
  const ver = /^#define U_ICU_VERSION "([^"]+)"$/m.exec(uvernum);
  if (!ver || ver[1] !== ICU_VERSION) throw new Error("[icu] " + COMMIT + " is ICU " + (ver && ver[1]) + ", pinned " + ICU_VERSION);
  const major = /^#define U_ICU_VERSION_MAJOR_NUM ([0-9]+)$/m.exec(uvernum)[1];
  const dataSha = sha256(join(src, DATA));
  if (dataSha !== DATA_SHA256) throw new Error("[icu] " + DATA + " hashes " + dataSha + ", pinned " + DATA_SHA256);

  const gni = readFileSync(join(src, "sources.gni"), "utf8");
  const objs = join(work, "obj"), tmp = store.tmp("icu");
  mkdirSync(join(tmp, "lib"), { recursive: true });
  const width = Math.max(1, availableParallelism());
  for (const lib of LIBS) {
    const srcs = gniSources(gni, lib.list), dir = join(objs, lib.name);
    mkdirSync(dir, { recursive: true });
    const flags = [...target.flags, ...ICU_CXXFLAGS, ...[...DEFINES, ...lib.defines].map((d) => "-D" + d),
                   "-I", join(src, "source", "common"), "-I", join(src, "source", "i18n")];
    const out = srcs.map((s, i) => join(dir, i + "-" + s.split("/").pop().replace(/\.cpp$/, ".o")));
    console.log("[icu] " + lib.name + ": " + srcs.length + " sources, " + width + " at a time");
    await pool(srcs.map((s, i) => [target.cxx, ...flags, "-c", join(src, s), "-o", out[i]]), width, work);
    must(run(target.ar, ["rcs", join(tmp, "lib", "lib" + lib.name + ".a"), ...out]), "ar " + lib.name);
  }
  /* The data is ICU's common archive under its static entry point `icudt<major>_dat` (udata.cpp's
     U_ICUDATA_ENTRY_POINT), 16-byte aligned as Chromium's scripts/make_data_cpp.py (wasm, whose toolchain takes
     no assembly) and scripts/make_data_assembly.py (native) align it. */
  const entry = "icudt" + major + "_dat", file = join(src, DATA);
  const dataSrc = join(work, target.name === "wasm64" ? "icudata.c" : "icudata.S");
  writeFileSync(dataSrc, target.name === "wasm64"
    ? "_Alignas(16) const unsigned char " + entry + "[] = {\n#embed \"" + file + "\"\n};\n"
    : "\t.section .rodata\n\t.balign 16\n\t.globl " + entry + "\n\t.type " + entry + ", @object\n" + entry +
      ":\n\t.incbin \"" + file + "\"\n\t.size " + entry + ", . - " + entry + "\n\t.section .note.GNU-stack,\"\",@progbits\n");
  must(run(target.cc, [...target.flags, ...(target.name === "wasm64" ? ["-std=c23"] : []), "-c", dataSrc,
                       "-o", join(objs, "icudata.o")]), "cc " + dataSrc);
  must(run(target.ar, ["rcs", join(tmp, "lib", "libicudata.a"), join(objs, "icudata.o")]), "ar icudata");
  for (const d of ["common", "i18n"])
    cpSync(join(src, "source", d, "unicode"), join(tmp, "include", "unicode"), { recursive: true });
  const version = { icu: ICU_VERSION, chromium: tag, commit: COMMIT, data: DATA, dataSha256: dataSha,
                    dataBytes: statSync(join(src, DATA)).size };
  writeFileSync(join(tmp, "version.json"), JSON.stringify(version) + "\n");
  const pin = store.publishTree(tmp, name);
  rmSync(work, { recursive: true, force: true });
  console.log("[icu] " + target.name + " " + id + " -> " + pin);
  return answer(pin);
}

/* The two targets the engine is built for. The wasm64 build's emcc carries `wasmFlags`, engine/build.mjs's
   WASM_TARGET and WASM_SJLJ, which every object of that link must; the native build's is the system clang. */
export function icuWasm64(emsdk, wasmFlags) {
  const em = join(emsdk, "upstream", "emscripten");
  return { name: "wasm64", cxx: join(em, "em++"), cc: join(em, "emcc"), ar: join(em, "emar"), flags: wasmFlags,
           unroot: (s) => s.split(emsdk).join("<emsdk>") };
}
export const ICU_NATIVE = { name: "native", cxx: "clang++", cc: "clang", ar: "llvm-ar", flags: [], unroot: (s) => s };
