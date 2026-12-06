/* libcurl-impersonate, the trusted zone's network stack, built from pinned sources into the object store.
 *
 * The pin is one curl-impersonate commit, fetched by git and checked by its commit id. Its CMakeLists.txt pins
 * every dependency by version and the SHA256 of a tarball; each tarball is fetched or reproduced here and
 * checked against that hash, then handed to the superbuild as a local file, so the superbuild downloads
 * nothing and checks the same hash again. The result is the tree `curl-impersonate-<32 hex>`, named by a hash
 * of this file (which holds every pin), the platform's tools (`platform`) and cmake.
 *
 *   node engine/curl_impersonate.mjs     builds or finds the tree and prints { include, lib, libs } */

import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { cpSync, existsSync, mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { availableParallelism } from "node:os";
import { dirname, isAbsolute, join } from "node:path";
import { fileURLToPath } from "node:url";
import { objStore, toolIdentity } from "./obj_store.mjs";

const SELF = fileURLToPath(import.meta.url);
const REPO = "https://github.com/lexiforest/curl-impersonate.git";
const COMMIT = "050900aaeb01946c27362033f9b65033a7e03499";

/* The dependencies the superbuild at COMMIT fetches, by the stem of its `<STEM>_URL` and `<STEM>_URL_HASH`. */
const STEMS = ["ZLIB", "ZSTD", "BROTLI", "BORINGSSL", "NGHTTP2", "NGTCP2", "NGHTTP3", "CARES", "CURL"];

/* BoringSSL is pinned by commit and a SHA256 of GitHub's zip of it, which GitHub's archive endpoint refuses
   here and `git archive --format=zip` does not reproduce at any compression level. It is fetched by git from
   its upstream host at the pinned commit, checked by that commit id, and handed over as a tar of the commit,
   whose SHA256 is this one. */
const BORINGSSL_GIT = "https://boringssl.googlesource.com/boringssl";
const BORINGSSL_TAR_SHA256 = "347252dad6dc613ecb62d4d72f47d21d3f64ad9a2bbf5770f18de7a0e60e5361";

const run = (cmd, args, opts) => spawnSync(cmd, args, { encoding: "utf8", maxBuffer: 1 << 28, ...opts });
function must(r, what) {
  if (r.status !== 0)
    throw new Error("[curl-impersonate] " + what + " failed (rc=" + r.status + (r.error ? ", " + r.error.message : "") +
                    ")\n" + (r.stderr || "").slice(-4000));
  return r.stdout || "";
}
/* A path as CMake reads it: forward slashes on every OS, since a backslash in a CMake string is an escape. */
const cmakePath = (p) => p.split("\\").join("/");
const sha256 = (file) => createHash("sha256").update(readFileSync(file)).digest("hex");

/* One commit of `url` into a fresh repository at `dir`, checked out; answers nothing and refuses a fetch
   whose object is not `commit`. git computes every object's id from its bytes as it indexes the pack. */
function gitCommit(url, commit, dir) {
  rmSync(dir, { recursive: true, force: true });
  must(run("git", ["init", "-q", dir]), "git init " + dir);
  must(run("git", ["-C", dir, "config", "core.autocrlf", "false"]), "git config " + dir);
  must(run("git", ["-C", dir, "fetch", "-q", "--depth", "1", url, commit]), "git fetch " + url + " " + commit);
  const got = must(run("git", ["-C", dir, "rev-parse", "FETCH_HEAD^{commit}"]), "git rev-parse").trim();
  if (got !== commit) throw new Error("[curl-impersonate] " + url + " answered " + got + " for commit " + commit);
  must(run("git", ["-C", dir, "checkout", "-q", "--detach", commit]), "git checkout " + commit);
}

/* The superbuild's top-level `set(NAME "value")` assignments, answered by name with `${NAME}` references
   expanded; a reference to a name it does not set is refused rather than left unexpanded. */
function cmakeSets(text) {
  const raw = new Map();
  for (const m of text.matchAll(/^set\(([A-Z0-9_]+) "([^"]*)"\)$/gm)) if (!raw.has(m[1])) raw.set(m[1], m[2]);
  const get = (name) => {
    if (!raw.has(name)) throw new Error("[curl-impersonate] the superbuild sets no " + name);
    return raw.get(name).replace(/\$\{([A-Za-z0-9_]+)\}/g, (_, n) => get(n));
  };
  return { get };
}

/* The tarball `url` names, at `out`. A release asset is fetched as served. A GitHub archive of a tag is
   reproduced from git: GitHub serves `git archive --format=tar` of the tag under `<repo>-<tag less a leading
   v>/`, compressed by GNU `gzip -n`, which matches the pinned hash of both archives the superbuild names. The
   archive takes no end-of-line conversion (a Windows git's core.autocrlf would rewrite its text files), and
   another gzip's deflate (macOS's own) writes other bytes, so GNU gzip is required. */
function obtain(url, out, work) {
  let m;
  if ((m = /^https:\/\/github\.com\/[^/]+\/[^/]+\/releases\/download\//.exec(url))) {
    must(run("curl", ["-fsSL", "--retry", "3", "-o", out, url]), "curl " + url);
  } else if ((m = /^(https:\/\/github\.com\/[^/]+\/([^/]+))\/archive\/(?:refs\/tags\/)?([^/]+)\.tar\.gz$/.exec(url))) {
    const [, repo, name, tag] = m, dir = join(work, "git-" + name);
    const gzip = run("gzip", ["--version"]);
    if (!/^gzip [0-9]/.test(gzip.stdout || ""))
      throw new Error("[curl-impersonate] `gzip` is not GNU gzip (" + JSON.stringify((gzip.stdout || gzip.stderr ||
                      String(gzip.error)).split("\n")[0]) + "); install it (macOS: brew install gzip) ahead of the " +
                      "system's on PATH");
    rmSync(dir, { recursive: true, force: true });
    must(run("git", ["init", "-q", dir]), "git init " + dir);
    must(run("git", ["-C", dir, "config", "core.autocrlf", "false"]), "git config " + dir);
    must(run("git", ["-C", dir, "fetch", "-q", "--depth", "1", repo + ".git", "refs/tags/" + tag + ":refs/tags/" + tag]),
         "git fetch " + repo + " tag " + tag);
    const prefix = name + "-" + tag.replace(/^v(?=[0-9])/, "") + "/";
    must(run("bash", ["-c", 'set -o pipefail; git -C "$1" archive --format=tar --prefix="$2" "refs/tags/$3" | gzip -cn > "$4"',
                      "archive", dir, prefix, tag, out]), "git archive " + name + " " + tag);
    rmSync(dir, { recursive: true, force: true });
  } else throw new Error("[curl-impersonate] no route obtains " + url + "; the superbuild's pins moved");
}

/* This OS's compile of the tree, as the host's Rust target links it: the compilers, the tools whose versions name
   the tree ([name, program, version argv, version pattern]), the superbuild's own arguments, and the static
   library's file name, and the environment cmake runs in. On Windows (x86_64-pc-windows-msvc) that is the
   superbuild's MSVC route in the x64 developer environment of the newest Visual Studio with the x64 C++ tools,
   which this finds and enters itself (vswhere, vcvars64.bat) as upstream's win/build.bat does, so the caller's
   environment stays one cargo can link in: that install's own clang-cl (its "C++ Clang tools", VC.Llvm.Clang),
   named by its path because MSVC's STL accepts only the Clang versions its own release supports and another
   LLVM may come first on PATH, MSVC's link.exe named by its path because Git for Windows puts a coreutils
   `link` on PATH, the static runtime the host's .cargo/config.toml links (MultiThreaded), and
   NASM for BoringSSL's assembly; curl names its static archive `<name>.lib` beside the DLL's `<name>_imp.lib`.
   On macOS the deployment target is rustc's default for aarch64-apple-darwin, so neither half is newer than the
   link. */
let PLATFORM = null;
const platform = () => (PLATFORM ??= platformOf());
function platformOf() {
  const unix = (args) => ({ cc: "clang", cxx: "clang++", args, lib: "libcurl-impersonate.a", env: process.env,
                            tools: [["clang", "clang", ["--version"], /clang version/],
                                    ["clang++", "clang++", ["--version"], /clang version/]] });
  if (process.platform === "linux") return unix([]);
  if (process.platform === "darwin") return unix(["-DCMAKE_OSX_DEPLOYMENT_TARGET=11.0"]);
  if (process.platform !== "win32") throw new Error("[curl-impersonate] no build for platform " + process.platform);
  const env = msvcEnvironment(), vc = env.VCToolsInstallDir;
  if (!vc) throw new Error("[curl-impersonate] vcvars64.bat set no VCToolsInstallDir");
  const link = join(vc, "bin", "Hostx64", "x64", "link.exe");
  if (!existsSync(link)) throw new Error("[curl-impersonate] the developer environment has no x64 linker at " + link);
  if (!env.VCINSTALLDIR) throw new Error("[curl-impersonate] vcvars64.bat set no VCINSTALLDIR");
  const clang = join(env.VCINSTALLDIR, "Tools", "Llvm", "x64", "bin", "clang-cl.exe");
  if (!existsSync(clang)) throw new Error("[curl-impersonate] the Visual Studio install has no clang-cl at " + clang);
  return { cc: cmakePath(clang), cxx: cmakePath(clang), lib: "libcurl-impersonate.lib", env,
           args: ["-DCMAKE_LINKER=" + cmakePath(link), "-DCMAKE_MSVC_RUNTIME_LIBRARY=MultiThreaded",
                  "-DCMAKE_POLICY_DEFAULT_CMP0091=NEW"],
           tools: [["clang-cl", clang, ["--version"], /clang version/],
                   ["link", link, ["/?"], /Incremental Linker Version/],
                   ["nasm", "nasm", ["-v"], /NASM version/]] };
}

/* The environment vcvars64.bat of the newest Visual Studio with the x64 C++ tools and their Clang sets, as `set`
   prints it. */
function msvcEnvironment() {
  const vswhere = join(process.env["ProgramFiles(x86)"] || "", "Microsoft Visual Studio", "Installer", "vswhere.exe");
  if (!existsSync(vswhere)) throw new Error("[curl-impersonate] no Visual Studio installer at " + vswhere);
  const install = must(run(vswhere, ["-latest", "-products", "*", "-requires",
                                     "Microsoft.VisualStudio.Component.VC.Tools.x86.x64",
                                     "Microsoft.VisualStudio.Component.VC.Llvm.Clang", "-property",
                                     "installationPath"]), "vswhere").trim();
  if (!install) throw new Error("[curl-impersonate] no Visual Studio holds the x64 C++ tools and their Clang " +
                                "(VC.Tools.x86.x64, VC.Llvm.Clang)");
  const vcvars = join(install, "VC", "Auxiliary", "Build", "vcvars64.bat");
  /* cmd's /s /c drops the outer quotes and runs the rest as written. */
  const out = must(run("cmd.exe", ["/d", "/s", "/c", "\"\"" + vcvars + "\" >nul && set\""],
                       { windowsVerbatimArguments: true }), "vcvars64.bat");
  const env = {};
  for (const line of out.split(/\r?\n/)) {
    const eq = line.indexOf("=");
    if (eq > 0) env[line.slice(0, eq)] = line.slice(eq + 1);
  }
  return env;
}

/* The tree's identity: every pin is in this file, so its text stands for them, beside the tools that compile. */
function treeId() {
  const same = (s) => s;
  const h = createHash("sha256").update(readFileSync(SELF)).update(process.platform);
  for (const [name, program, argv, ok] of platform().tools) h.update(toolIdentity(name, program, argv, ok, [], same));
  return h.update(toolIdentity("cmake", "cmake", ["--version"], /cmake version/, [], same))
    .update(toolIdentity("ninja", "ninja", ["--version"], /^[0-9]+\.[0-9]+/, [], same))
    .digest("hex").slice(0, 32);
}

/* The include directory, static library and the libraries a static link adds of the tree at `home`. */
const treePaths = (home) => ({ include: join(home, "include"), lib: join(home, "lib", platform().lib),
                               libs: readFileSync(join(home, "libs"), "utf8").trim().split(/\s+/)
                                 .map((l) => l.replace(/@deps/g, join(home, "lib", "deps"))) });

/* The tree's name in the store: its kind and its identity. */
export const curlTreeName = () => "curl-impersonate-" + treeId();

/* treePaths of the store's own copy of the tree, for a shell's cargo that outlives this process (a pin ends with
   it), or null where the store does not hold it. Never builds: only a build in its slot does. */
export function curlStoredTree(store) {
  const home = join(store.dir, curlTreeName());
  return existsSync(join(home, "libs")) ? treePaths(home) : null;
}

/* The stored tree's include directory, static library and the libraries a static link adds, read from this
   build's pin; built first on a miss. */
export function curlImpersonate(store) {
  const id = treeId(), name = curlTreeName();
  const answer = treePaths;
  const hit = store.pinTree(name);
  if (hit) { console.log("[curl-impersonate] " + id + " (stored) -> " + hit); return answer(hit); }

  const os = platform(), inEnv = { env: os.env };
  const work = join(dirname(store.dir), "curl-impersonate-work-" + id + "." + process.pid);
  rmSync(work, { recursive: true, force: true });
  mkdirSync(join(work, "dl"), { recursive: true });
  console.log("[curl-impersonate] building " + id + " from " + COMMIT + " in " + work);
  const src = join(work, "src");
  gitCommit(REPO, COMMIT, src);

  const listsFile = join(src, "CMakeLists.txt");
  let lists = readFileSync(listsFile, "utf8");
  const vars = cmakeSets(lists);
  for (const stem of STEMS) {
    const url = vars.get(stem + "_URL"), hash = /^SHA256=([0-9a-f]{64})$/.exec(vars.get(stem + "_URL_HASH"));
    if (!hash) throw new Error("[curl-impersonate] the superbuild pins " + stem + " by no SHA256");
    let file, want = hash[1];
    if (stem === "BORINGSSL") {
      const commit = vars.get("BORINGSSL_COMMIT"), dir = join(work, "git-boringssl");
      gitCommit(BORINGSSL_GIT, commit, dir);
      file = join(work, "dl", "boringssl-" + commit + ".tar");
      must(run("git", ["-C", dir, "archive", "--format=tar", "--prefix=boringssl-" + commit + "/", "-o", file, commit]),
           "git archive boringssl");
      rmSync(dir, { recursive: true, force: true });
      want = BORINGSSL_TAR_SHA256;
    } else {
      file = join(work, "dl", url.split("/").pop());
      obtain(url, file, work);
    }
    const got = sha256(file);
    if (got !== want) throw new Error("[curl-impersonate] " + stem + " from " + url + " hashes " + got + ", pinned " + want);
    console.log("[curl-impersonate] " + stem.padEnd(9) + " sha256 " + got + "  " + url);
    /* The superbuild's own assignment is replaced by the verified file; it checks the hash again on extract. */
    const line = new RegExp("^set\\(" + stem + "_URL \"[^\"]*\"\\)$", "m");
    lists = lists.replace(line, "set(" + stem + "_URL \"" + cmakePath(file) + "\")");
    if (stem === "BORINGSSL")
      lists = lists.replace(/^set\(BORINGSSL_URL_HASH "[^"]*"\)$/m, "set(BORINGSSL_URL_HASH \"SHA256=" + want + "\")");
  }
  writeFileSync(listsFile, lists);

  /* libidn2 is off: the zone hands curl URLs Lexbor's URL parser has already serialized, whose hosts are ASCII
     (URL §3.3 IDNA, domain to ASCII), so curl converts no host. */
  const build = join(work, "build"), prefix = join(work, "install");
  must(run("cmake", ["-S", src, "-B", build, "-G", "Ninja", "-DCMAKE_C_COMPILER=" + os.cc,
                     "-DCMAKE_CXX_COMPILER=" + os.cxx, ...os.args,
                     "-DUSE_LIBIDN2=OFF", "-DCURL_IMPERSONATE_VERSION=" + COMMIT.slice(0, 9),
                     "-DSUBJOBS=" + availableParallelism(), "-DCMAKE_INSTALL_PREFIX=" + cmakePath(prefix)],
           { stdio: ["ignore", "inherit", "pipe"], ...inEnv }), "cmake configure");
  must(run("cmake", ["--build", build, "--target", "curl-impersonate"],
           { stdio: ["ignore", "inherit", "pipe"], ...inEnv }), "cmake --build");
  must(run("cmake", ["--install", build], { stdio: ["ignore", "inherit", "pipe"], ...inEnv }), "cmake --install");

  /* The static link line is curl's own Libs.private, with the private dependency directory the install wrote. */
  const pc = readFileSync(join(prefix, "lib", "pkgconfig", "libcurl-impersonate.pc"), "utf8");
  const priv = /^Libs\.private: (.*)$/m.exec(pc);
  if (!priv) throw new Error("[curl-impersonate] libcurl-impersonate.pc states no Libs.private");
  const tmp = store.tmp("curl-impersonate");
  mkdirSync(join(tmp, "lib"), { recursive: true });
  cpSync(join(prefix, "include"), join(tmp, "include"), { recursive: true });
  cpSync(join(prefix, "lib", os.lib), join(tmp, "lib", os.lib));
  cpSync(join(prefix, "lib", "curl-impersonate"), join(tmp, "lib", "deps"), { recursive: true });
  const deps = readdirSync(join(tmp, "lib", "deps")).filter((f) => f.endsWith(".a") || f.endsWith(".lib"));
  if (deps.length === 0) throw new Error("[curl-impersonate] the install wrote no dependency archives");
  /* A pin moves the tree, so the stored line names the dependency directory `@deps`, which `answer` resolves. */
  /* `-l<name>` is `<name>.lib` to MSVC's link and `lib<name>.a` to a Unix linker; a dependency archive the
     superbuild wrote under the other spelling (its zlib is `libzs.lib` on Windows) is named by its path. */
  const spelled = (n) => (os.lib.endsWith(".lib") ? n + ".lib" : "lib" + n + ".a");
  const line = priv[1].replace(/\$\{libdir\}\/curl-impersonate/g, "@deps").trim().split(/\s+/).map((l) => {
    const n = /^-l(.+)$/.exec(l)?.[1];
    if (n === undefined || deps.includes(spelled(n))) return l;
    const other = ["lib" + n + ".lib", n + ".lib", "lib" + n + ".a"].find((f) => deps.includes(f));
    return other === undefined ? l : "@deps/" + other;
  });
  for (const l of line)
    if (isAbsolute(l) || /^[A-Za-z]:[\\/]/.test(l) || (l.startsWith("-L") && l !== "-L@deps"))
      throw new Error("[curl-impersonate] Libs.private names " + l + ", outside the tree");
  writeFileSync(join(tmp, "libs"), line.join(" ") + "\n");
  const pin = store.publishTree(tmp, name);
  rmSync(work, { recursive: true, force: true });
  console.log("[curl-impersonate] " + id + " -> " + pin);
  return answer(pin);
}

if (process.argv[1] === SELF) {
  const t = curlImpersonate(objStore(dirname(SELF)));
  console.log(JSON.stringify(t));
}
