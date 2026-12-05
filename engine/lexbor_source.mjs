/* Lexbor compiled natively for the programs that link it alone: the tree-construction runner
 * (engine/treegate.mjs) and the URL rows runner (testing/url_rows.mjs). The engine itself compiles lexbor's
 * sources in its own compile (engine/build.mjs, SHARED_SOURCES); this archive is compiled from the same
 * sources with clang in the engine's development regime, so check.h's asserts are live in it as they are in
 * the engine's dev program.
 *
 * The archive is named by what produced it (the compiler's version text, the flags, and the bytes of every
 * `.c` and `.h` under `source/lexbor`) and published into the shared object store, so a stale archive has a
 * different name from the one asked for and is never linked. */
import { mkdirSync, readdirSync, readFileSync, rmSync } from "node:fs";
import { join, relative } from "node:path";
import { createHash } from "node:crypto";
import { spawnSync } from "node:child_process";
import { objStore, toolIdentity } from "./obj_store.mjs";

/* Every `.c` and `.h` under `<srcDir>/lexbor`, sorted, as paths relative to that root, so the id is a fact
   about the content and not about where the tree is checked out. */
function lexborFiles(srcDir) {
  const root = join(srcDir, "lexbor");
  const walk = (dir, out) => {
    for (const e of readdirSync(dir, { withFileTypes: true }).sort((a, b) => (a.name < b.name ? -1 : 1))) {
      const p = join(dir, e.name);
      if (e.isDirectory()) walk(p, out);
      else if (e.name.endsWith(".c") || e.name.endsWith(".h")) out.push(p);
    }
    return out;
  };
  return { root, files: walk(root, []) };
}

export function lexborSourceId(srcDir) {
  const { root, files } = lexborFiles(srcDir);
  const h = createHash("sha256");
  for (const p of files) h.update(relative(root, p).replace(/\\/g, "/")).update(readFileSync(p));
  return h.digest("hex").slice(0, 16);
}

/* A failed spawn and a tool that could not start are different facts; the second puts its reason in `error`. */
function mustRun(tag, cmd, args, what) {
  const r = spawnSync(cmd, args, { encoding: "utf8" });
  if (r.status === 0) return;
  throw new Error(`[${tag}] lexbor: ${cmd} ${what} ` +
                  (r.error ? `could not be run (${r.error.code || r.error.message})`
                           : `exited ${r.status === null ? "on signal " + r.signal : r.status}`) +
                  "\n" + (r.stderr || ""));
}

/* The path of the archive this tree's lexbor compiles to, built on a miss. Throws when a compile fails. */
export function lexborNativeArchive(engineDir, tag) {
  const src = join(engineDir, "lexbor", "source");
  const flags = ["-O1", "-g", "-fno-omit-frame-pointer", "-D_GNU_SOURCE", "-DENABLE_DUMPS", "-DAPICLIENT_DEV=1",
                 "-Werror=implicit-function-declaration", "-Werror=incompatible-pointer-types-discards-qualifiers",
                 "-I", join(engineDir, "qjs"), "-I", join(engineDir, "host"), "-I", src];
  const unroot = (s) => s.split(engineDir).join("<engine>");
  const ccId = toolIdentity(`clang(${tag})`, "clang", ["--version"], /clang version [0-9]/, flags, unroot);
  const arId = toolIdentity(`ar(${tag})`, "ar", ["--version"], /[0-9]+\.[0-9]+/, [], unroot);
  const srcId = lexborSourceId(src);
  const id = createHash("sha256").update("apiclient-lexbor-native-v2\0" + ccId + "\0" + arId + "\0" + srcId)
                                 .digest("hex").slice(0, 32);
  const name = "liblexbor_static-" + id + ".a";
  const store = objStore(engineDir);
  const hit = store.pin(name);
  if (hit) {
    console.log(`[${tag}] lexbor ${hit} (source ${srcId}, clang+flags ${ccId})`);
    return hit;
  }
  const sources = lexborFiles(src).files.filter((p) => p.endsWith(".c"));
  const work = join(engineDir, ".work", "lexbor-native-" + process.pid);
  rmSync(work, { recursive: true, force: true });
  mkdirSync(work, { recursive: true });
  console.log(`[${tag}] compiling lexbor natively: ${sources.length} sources -> ${join(store.dir, name)}`);
  const objs = sources.map((s, i) => join(work, i + ".o"));
  sources.forEach((s, i) => mustRun(tag, "clang", [...flags, "-c", "-o", objs[i], s], s));
  const tmp = store.tmp("liblexbor_static.a");
  mustRun(tag, "ar", ["rcs", tmp, ...objs], name);
  const pin = store.publish(tmp, name);
  rmSync(work, { recursive: true, force: true });
  console.log(`[${tag}] lexbor OK -> ${pin} (source ${srcId})`);
  return pin;
}
