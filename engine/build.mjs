/* Engine build: compiles, links, stamps and installs, and runs no document. The wasm build of engine/qjs, the
 * host scheduler and Lexbor is the shipped engine; `native` builds the same sources as the native development
 * program. engine/stages.mjs runs what this installs.
 *
 *   node engine/build.mjs                  -> engine/host/out/abi/qjs.mjs + qjs.wasm, the smoke program
 *                                             out/qjs.js, and the dev native program out/qjs-native-none
 *   node engine/build.mjs native [release] -> the native program alone (out/qjs-native-none[-release])
 *   node engine/build.mjs native leak|address|undefined -> the same under that sanitizer
 *   node engine/build.mjs native reach     -> the reach recorder's program and its reach table
 *   node engine/build.mjs native-host [release] -> the wasm build and the native host (host/) that runs it
 */
import { spawnSync, spawn } from "node:child_process";
import { mkdirSync, existsSync, copyFileSync, readdirSync, writeFileSync, readFileSync, renameSync, rmSync, openSync, closeSync, symlinkSync } from "node:fs";
import { dirname, join, resolve, relative, isAbsolute, sep } from "node:path";
import { cpus } from "node:os";
import { createHash } from "node:crypto";
import { fileURLToPath } from "node:url";
import { stampArtifact, unstampArtifact, gateRevision, revisionLines } from "./gate_revision.mjs";
import { emsdkNode, JSPI_NODE_FLAGS } from "./vehicle.mjs";
import { objStore, toolIdentity } from "./obj_store.mjs";
import { nativeHostLibs } from "./native_libs.mjs";
import { icuWasm64, ICU_NATIVE } from "./icu.mjs";
import { icuLinked } from "./icu_binding.mjs";
import { libjpegTurbo } from "./libjpeg_turbo.mjs";
import { libpng } from "./libpng.mjs";
import { importDifferences, wasmImports } from "./abi_imports.mjs";
import { libwebp } from "./libwebp.mjs";
import { skcms } from "./skcms.mjs";
import { wuffs } from "./wuffs.mjs";
import { harfbuzz } from "./harfbuzz.mjs";
import { installReachTable, pruneReachStore, writeReachTable } from "./reach_table.mjs";
import { buildNativeHost } from "./native_host.mjs";
import { STAGE_KIND, STAGE_HOST, ACT, onHost, skipped, report } from "./stage_report.mjs";
import { OUT, ABI_DIR, ABI_STAGE, SMOKE_JS, EMSDK, SAN_KIND, nativeTarget, nativeProgramPath, AUDIT_CODEGEN,
         AUDIT_PASSES } from "./build_targets.mjs";

/* The words this compile takes. A word that chooses documents to run (`min`, `gates`) is engine/stages.mjs's, so
   it is refused here rather than ignored: an ignored word answers a request for stages with a compile alone. */
const BUILD_WORDS = ["native", "native-host", "reach", "release", "dev", "audit", "assert", ...Object.keys(SAN_KIND),
                     "--list-sources", "--list-smoke-sources", "--list-include-roots"];
const STRAY_WORDS = process.argv.slice(2).filter((w) => !BUILD_WORDS.includes(w));
const REGIME_WORDS = ["dev", "release", "audit"].filter((w) => process.argv.includes(w));
if (STRAY_WORDS.length || REGIME_WORDS.length > 1) {
  console.error("[build] REFUSED — " + (STRAY_WORDS.length ? "this build does not take " + STRAY_WORDS.join(" ")
                                                           : "`" + REGIME_WORDS.join("` and `") + "` name " +
                                                             REGIME_WORDS.length + " regimes") +
                ". It compiles, links, stamps and installs (" + BUILD_WORDS.join(" ") + "); the stages that run " +
                "documents are `node engine/stages.mjs native|native-host|gates [min]`, run after it.");
  process.exit(2);
}


/* Declared at module scope and above every reader. The `native` target reads it during module evaluation, so
   a `const` below that point is in its temporal dead zone; the module-level reader below needs it at depth
   zero. `node --check` passes on both mistakes, so only running each target catches them. */
/* `-Wno-array-bounds` is not in this list, and array bounds is an error rather than a warning: muting the
   class hides real out-of-bounds writes. A false positive is narrowed at its site with the reason written
   down, never by re-muting the class or demoting it to a warning.
   `clang` and `emcc` (which is clang) are the only compilers this build spawns, so every entry is a clang
   spelling; `-Wno-unknown-warning-option` would swallow a GCC-only one and it would mute nothing.
   `-Wno-unused`, `-Wno-sign-compare` and `-Wno-format-overflow` are unmeasured, not decided.
   A component record's read accessor returns a const pointer and only its `_for_write` accessor captures, so a
   discarded qualifier is a write that skipped the capture: an error, never a warning.
   A format whose conversions are not its arguments reads whatever stands where the argument would: an error too. */
/* Named residual: `-Wno-implicit-fallthrough` is a live suppression that only engine/qjs needs. What is not
   covered: host sources compile with implicit fallthrough muted, because the flag set is global, while
   engine/qjs's switch-based interpreter falls through on purpose. What the next diff builds: a per-source
   warning set at the compile spawn (host sources get `-Werror=implicit-fallthrough`, engine/qjs does not),
   which the object cache admits because an object's name is keyed on (source path, flags). How its absence
   would show: a `case` in a host switch that falls into the next one compiles silently. */
const QUIET_WARNINGS = ["-Wno-unknown-warning-option", "-Wno-unused", "-Wno-sign-compare",
  "-Wno-format-overflow", "-Wno-implicit-fallthrough",
  "-Werror=implicit-function-declaration", "-Werror=array-bounds",
  "-Werror=incompatible-pointer-types-discards-qualifiers", "-Werror=format"];


const ENGINE = dirname(fileURLToPath(import.meta.url));
const QJS = join(ENGINE, "qjs");
/* The shipped engine is the wasm64 (Memory64) target, and this is its address space: the largest memory V8
   grows a Memory64 instance to, kV8MaxWasmMemory64Pages (262144) pages of 64 KiB on a 64-bit host, which is
   16 GiB (v8 src/wasm/wasm-limits.h, the same at branch-heads/15.5, which Chrome 155 ships, and at main; it
   equals the JS API's kSpecMaxMemory64Pages). The allocator refuses at it (`-sMAXIMUM_MEMORY`), and the native
   host is handed the same number as the address-space ceiling it arms (test_forced.c's native_ceiling_arm), so
   the RAM floor the engine sells its tail at exists on both hosts. */
const WASM_ADDRESS_BYTES = 262144 * 65536;
/* The wasm target, on every emcc compile and link: an object compiled for wasm32 cannot link into wasm64.
   `-m64` is clang's spelling, which emcc maps to MEMORY64=1 and prefers over the deprecated `-sMEMORY64`. */
const WASM_TARGET = ["-m64"];
/* Setjmp lowered to Wasm exception handling, on every compile and link. Emscripten's default lowering sends each
   call in a function that calls setjmp through a JS `invoke_*` import, which JSPI wraps in WebAssembly.Suspending,
   and V8 throws SuspendError for a Suspending import called on a stack no promising export holds, whatever it
   returns; quickjs.c's fg_write would then run only under qjs_step. `link` refuses an artifact importing one.
   The exception handling is the standardized proposal (exnref, `try_table`), which the native host's runtime
   compiles and emscripten's default legacy opcodes it refuses (wasmtime's code_translator.rs: "legacy exception
   handling proposal is not supported"); Chrome and emsdk's node run both. */
const WASM_SJLJ = ["-sSUPPORT_LONGJMP=wasm", "-sWASM_LEGACY_EXCEPTIONS=0"];
const HOST = join(ENGINE, "host");
/* The out directory is engine/build_targets.mjs's, which the stage runner reads; this file's own HOST names the
   same tree. */
if (OUT !== join(HOST, "out")) throw new Error(`[build] build_targets.mjs puts OUT at ${OUT}, outside ${HOST}`);
/* THE CHECKOUT ROOT, and the only thing anything here is allowed to state an in-tree path relative to. §Testing
   runs every gate from a frozen snapshot, so the absolute path of this tree is a fact about one directory that
   existed for one afternoon — anything derived from it (a cache key, a `__FILE__`, an emitted manifest) is a
   claim about a place rather than about the program. */
const ROOT = resolve(ENGINE, "..");

/* `--list-sources` answers WHAT THE PROGRAM IS and exits — a lane's `clang -fsyntax-only` shells back into this
   file to ask, and a list with build output in front of it is not a list.
   `--list-include-roots` answers WHERE ITS HEADERS COME FROM, for the same reason and to the same rule: the
   compiler is handed these roots and nobody else may restate them. gate_revision.mjs's dangling-include check
   had its own copy of the list — four roots, hand-written — and a second program's extra `-I` made that copy
   wrong the day it landed, so the check declared a revision that BUILDS to be one that "cannot be built by
   anyone who checks it out". A confident false red is worse than a silent miss: it is the phantom §Testing
   describes, and the next real dangling include arrives in a report nobody believes. The answer stays a LIST
   OF SOURCE SETS rather than a flat union even while there is one set, because that is what stops the check
   answering "fine" to a unit including a header its own compiler is never given — which is precisely the
   include it exists to catch — and a shape that degenerates the moment the program count drops to one is a
   shape that has to be rebuilt the moment it rises again. */
const LIST_SOURCES = process.argv.includes("--list-sources");
/* `--list-smoke-sources` answers which of those are the smoke program's own: its entry and the units it alone
   links (SMOKE_UNITS). engine/probegate.mjs audits the probe rows over exactly this list. */
const LIST_SMOKE_SOURCES = process.argv.includes("--list-smoke-sources");
const LIST_INCLUDE_ROOTS = process.argv.includes("--list-include-roots");

const WORK = join(ENGINE, ".work");
const EMCC = join(EMSDK, "upstream", "emscripten", process.platform === "win32" ? "emcc.bat" : "emcc");

/* ASKED WHERE EMCC IS SPAWNED, NOT AT THE TOP OF THE FILE — the same fact the `--list-sources` header two
   screens down states about the first compile, one step further up. That header says "a mode whose whole contract is
   'answer and exit' had a compiler under it" and moved the COMPILE below both questions; the compiler's
   PRESENCE REQUIREMENT stayed above them, so the questions still could not be asked without the toolchain, and
   a requirement is as load-bearing as a call when it exits 1.
   Three things need no emscripten and all three were refused by it:
     * `--list-include-roots` and `--list-sources`, whose ENTIRE consumer is a lane running `clang
       -fsyntax-only` — the check CLAUDE.md §Testing requires of every change. A lane on a box with clang and no
       emsdk could not compute its own include roots, so the one verification a non-building lane owes was
       gated behind the toolchain for a host it was not touching.
     * the NATIVE target, which compiles and links with clang and never spawns EMCC at all. CLAUDE.md calls
       that host the engine's home — "real threads, a real CPU clock, a real `fork()` and a real sanitizer" —
       and the wasm host "ONE host among several"; requiring the one to build the other inverts that exactly,
       and it is also the host that carries ASan, which §Architecture prescribes BY NAME for memory crashes and
       which wasm32 cannot run.
   So the check is a function called at each spawn site. The message is unchanged and still says exactly what to
   run, which is the half worth keeping: "emcc not found" alone sends whoever hits it hunting for the version. */
/* The node a wasm program is spawned on (engine/vehicle.mjs's `wasmNode`), asked where it is spawned. */
const wasmNode = () => emsdkNode(EMSDK);
/* Why a spawnSync that did not exit 0 failed: a refused spawn (`r.error`, e.g. E2BIG for an over-long argument),
   a signal, or the tool's own status. */
function spawnFailure(r) {
  return r.error ? "could not be run (" + (r.error.code || "") + ": " + r.error.message + ")"
       : r.status === null ? "died on signal " + r.signal
       : "rc=" + r.status;
}
function requireEmcc() {
  if (existsSync(EMCC)) return EMCC;
  console.error("[build] emcc not found at " + EMCC + "\n" +
                "[build] provision it with engine/provision.sh, which installs the pinned emsdk (and every other " +
                "toolchain this tree needs) and is what the environment's setup script runs");
  process.exit(1);
}
mkdirSync(OUT, { recursive: true });
mkdirSync(ABI_DIR, { recursive: true });
mkdirSync(ABI_STAGE, { recursive: true });

/* Lexbor (HTML parser, DOM, CSS, selectors) is this project's own code: its sources are compiled into the
   engine by the same compile as qjs and the host, with the same flags and regimes (SHARED_SOURCES).
   The source is tracked, so there is nothing to provision and nothing to pin. It lives at engine/lexbor,
   vendored at v3.0.0 in one commit with the fork's delta in the next, which is what makes `git diff` against
   that baseline the answer to "what did we change" — the property the engine/qjs submodule has and the reason
   this is worth a directory in the tree.
   WHAT THIS REPLACED, so the next reader does not rebuild it: a clone into .work/lexbor-src guarded by a tag
   comparison. The clone ran only when the directory was ABSENT, so on any machine that already had a checkout
   the tag was decoration — editing it changed the build's REPORT and not one byte of what compiled. The later
   pin check fixed that for a MOVED checkout and still could not see an EDITED one, because a working-tree edit
   leaves HEAD on the tag; the moment tree construction needed an embedder seam in html/tree.c, the fork existed
   and the pin said the source was pristine. A pin that cannot see the edit is not a weaker pin, it is a false
   statement, and the fix is not a better comparison but a source the repository holds.
   An older comment here warned that engine/lexbor/source was "a second, git-ignored location that is empty in
   a fresh container". That was true of an ignored path and is the opposite of true for a tracked one: a fresh
   container now has the source before it has a network. */
const LEXBOR_DIR = join(ENGINE, "lexbor");
const LEXBOR_SRC = join(LEXBOR_DIR, "source");
if (!existsSync(join(LEXBOR_SRC, "lexbor", "html", "html.h"))) {
  console.error("[build] lexbor source missing at " + LEXBOR_SRC);
  console.error("[build]   it is TRACKED, not fetched — a checkout without it is incomplete, so this is a");
  console.error("[build]   broken working tree rather than a step somebody forgot to run.");
  process.exit(1);
}
const LEXBOR_INC = LEXBOR_SRC;
/* ── NO SOURCE THIS REPOSITORY DOES NOT TRACK MAY REACH A COMPILE ────────────────────────────────────────
   The walkers enumerate by extension and none of them asks git, which is correct and is why this exists.
   `walkC` below, and `lexbor_source.mjs`'s own walk, each take every `.c` (and for the content key
   every `.h`) under a root off `readdirSync`, recursively, with no tracked-list filter. Their comments argue
   for that and the argument is sound: "a list picked per component only ever describes what was needed the
   last time someone remembered to edit it." So the cure is NOT a hand-kept filter, which would be that same
   defect; it is a REFUSAL, because the source set is then still the directory and a directory that disagrees
   with the index is a build nobody can name a revision for.
   THE SHARED CHECKOUT IS WHAT MAKES IT LOAD-BEARING. Every lane works in ONE tree, so for the whole lifetime
   of any stray `.c` or `.h` a lane creates under a walked root — a baseline copy for a syntax check, a probe,
   a saved `.i`, an experiment — EVERY PEER'S BUILD COMPILES A DIFFERENT PROGRAM, and the failure lands under
   the peer's own subject while the lane that caused it never sees one. MEASURED: a lane's baseline copy of
   `engine.c` sat in `engine/host/solver/` for the span of two commands; any build in that window would have
   met duplicate symbols for every function in that file.
   That is why this check covers `.h` as well as `.c`: a stray header changes what a tracked source compiles.
   IT IS A THROW AND NOT A STAGE. A stage REPORTS, and this build's own verdict line says only the four
   compile and link stages can block "because only they decide whether an artifact EXISTS" — which is exactly
   what is wrong here, so a red that lets the link proceed would hand out the artifact this refusal is about.
   §Fix-the-ROOT: make the state impossible rather than describing it.
   WHAT IT DOES NOT COVER, AS A PROPERTY AND NOT A LIST: a file git tracks and nobody wants compiled. This
   asks only whether the index NAMES the path, so a committed stray is admitted — and that is the right line,
   because a committed file is a reviewable act by a named author at a named revision, which is the whole
   difference between this hazard and an ordinary bad diff. HOW ITS ABSENCE WOULD SHOW: a build whose
   `--stat`-sized source count disagrees with `git ls-files` over the same roots, which no line prints today.
   RETIREMENT: this record goes when the walkers take their root set from one declaration this check reads,
   so a fourth walked root cannot be added without being covered — MEASURED ABSENT with the command, so the
   condition is not born met: `grep -c 'WALKED_ROOTS' engine/build.mjs` answers 0 against `grep -c 'walkC('`
   answering nonzero as the armed control. */
let _trackedMemo = null;
function trackedPaths() {
  if (_trackedMemo) return _trackedMemo;
  const r = spawnSync("git", ["ls-files", "-z"], { cwd: ROOT, encoding: "utf8", maxBuffer: 1 << 28 });
  /* A CHECK THAT CANNOT ASK ITS QUESTION REFUSES RATHER THAN PASSING. git is already a hard dependency of
     this script — it resolves the revision and reads the cone's cleanliness before any compiler runs — so a
     failure here is a broken environment and never a tree to compile anyway. The `maxBuffer` is explicit
     because `spawnSync`'s default is ONE MEGABYTE and an exceeded buffer returns stdout TRUNCATED with the
     error on a field nobody reads, which for THIS consumer would silently shorten the tracked set and turn
     every unlisted source into a refusal — a confident accusation produced by the reader's own default. */
  if (r.status !== 0 || typeof r.stdout !== "string")
    throw new Error("[build] `git ls-files` failed (" + spawnFailure(r) + "), so the tracked set is unknown and no " +
                    "source enumeration below can be checked against it. git is already this script's " +
                    "dependency for the revision and the cone, so this is an environment fault: " +
                    String(r.stderr || "").trim());
  /* `\0` IS WRITTEN AS THE TWO-CHARACTER ESCAPE AND NEVER AS A LITERAL NUL BYTE, WHICH IS NOT STYLE: THE
     FIRST FORM OF THIS LINE CARRIED A REAL NUL AND IT MADE THIS FILE UNGREPPABLE. The two forms are
     behaviour-identical — verified by running both, not assumed — so nothing failed, no stage went red and
     the frozen build at the commit that introduced it passed 4 of 4. What a NUL changes is that `grep`
     classifies the file as BINARY: `grep -n <anything> engine/build.mjs` prints `binary file matches`, NO
     LINES AND NO NUMBERS, and EXITS 0, so a `<grep> && <act>` proceeds and the message reads like a tooling
     complaint rather than a hit somebody needs to read. `grep -c` and `grep -l` stay correct, which is what
     makes it quiet; `git diff` is unaffected because the byte sits past git's 8000-byte text heuristic
     window, so no review step in this tree can see it.
     IT LANDS ON THE ONE IDIOM CLAUDE.md PRESCRIBES MOST — "grep the entry a crash names", "read the
     accessor", "grep the tool for its own account of that mechanism" — so the file that silently stops
     answering those instructions is the build. Measured: the author of the NUL met `binary file matches` on
     this very file one command after writing it, attributed it to something pre-existing, worked around it
     with `-a`, and carried on; the symptom was in front of them and the rationalisation was cheaper than the
     question.
     THE GENERAL RULE IS THE ONE §AND-THE-SIBLING-OF-THAT-DEFECT ALREADY STATES FOR THE SECTION SIGN, WITH
     THE ROLES SWAPPED: there a blunt transform corrupted PROSE invisibly, here a hand-typed control
     character corrupted a file's GREPPABILITY invisibly, and the authoring rule is identical — a non-ASCII
     or control byte is written as an ESCAPE and never typed into the line. The tell is free and needs no
     command: you are about to put a byte in a string that your terminal cannot show you. */
  _trackedMemo = new Set(r.stdout.split("\0").filter(Boolean));
  return _trackedMemo;
}
function refuseStraySources(roots) {
  const tracked = trackedPaths(), stray = [];
  const walk = (dir) => {
    if (!existsSync(dir)) return;
    for (const e of readdirSync(dir, { withFileTypes: true })) {
      const q = join(dir, e.name);
      if (e.isDirectory()) walk(q);
      else if (e.name.endsWith(".c") || e.name.endsWith(".h")) {
        const rel = relative(ROOT, q).split(sep).join("/");
        if (!tracked.has(rel)) stray.push(rel);
      }
    }
  };
  for (const d of roots) walk(d);
  if (stray.length)
    throw new Error("[build] " + stray.length + " source file(s) under a walked root are NOT TRACKED by this " +
                    "repository, so this build would compile a program NO REVISION CONTAINS and its number " +
                    "would belong to nothing:\n  " + stray.join("\n  ") +
                    "\nThe walkers enumerate these roots BY EXTENSION with no index filter, deliberately, so " +
                    "a stray .c gives the linker duplicate symbols and a stray .h changes what a tracked " +
                    "source compiles. If this is a " +
                    "baseline copy for a syntax check, put it in the session scratchpad and compile it with " +
                    "`-x c` — the include set resolves unchanged. If it is meant to be built, commit it.");
}
/* AND THE REFUSAL IS ASKED HERE, AT THE TOP LEVEL, BEFORE ANY VERB OF THIS SCRIPT HAS CONSUMED A ROOT.
   IT SITS BELOW THE TWO DECLARATIONS ABOVE AND NOT BESIDE THE ROOT CONSTANTS, WHICH IS NOT A STYLE CHOICE:
   `_trackedMemo` is a `let`, so a call placed earlier in module order reaches it in its TEMPORAL DEAD ZONE
   and throws `Cannot access '_trackedMemo' before initialization` — function declarations hoist and `let`
   does not. Measured: that was this check's first form and it broke every verb of this script until the
   call moved. Anything inserted between here and the root constants must stay below these two functions.
   It is NOT deferred into the first consumer, because the three roots have SEVERAL consumers — the two emcc
   links and the native link — and a check placed in one of them is a
   check the other routes skip, which is the per-site plumbing whose omissions this file warns about one
   function down. Asking once, unconditionally, costs one `git ls-files` for every invocation including the
   ones that compile nothing, and that is the correct price: a tree holding a stray source cannot produce a
   number belonging to a revision under ANY verb, so there is no mode of this script for which the answer is
   allowed to differ. The roots are spelled here rather than derived because the walkers spell them too; the
   retirement condition at `refuseStraySources` is about exactly that duplication. */
refuseStraySources([join(HOST, "solver"), join(HOST, "browser"), join(HOST, "fixture"), join(LEXBOR_SRC, "lexbor")]);


// The solver core and the browser half are both in the program, and both entries are built: link() emits
// test_forced.c -> out/qjs.js and main.c -> out/abi/qjs.mjs, and neither may be dropped from the compile, since a
// translation unit no gate compiles is outside the gate.
/* Every .c under a directory, sorted — the same rule engine/wpt.mjs uses to decide what the gate links, and
   for the same reason its comment gives: a list picked per component only ever describes what was needed the
   last time someone remembered to edit it. */
function walkC(dir, out = []) {
  for (const e of readdirSync(dir, { withFileTypes: true })) {
    const p = join(dir, e.name);
    if (e.isDirectory()) walkC(p, out);
    else if (e.name.endsWith(".c")) out.push(p);
  }
  return out.sort();
}

const SOLVER = (f) => join(HOST, "solver", f);     // the Time-Travel Solver (the novel half)
/* THE TWO ENTRIES, NAMED — they are alternatives at the LINK and identical everywhere else, which is the whole
   reason both can be verified for the price of one. test_forced.c owns main() and runs on load; main.c owns the
   qjs_* ABI the native host and the wasm drivers call and must not run on load. Both are the renderer's
   programs: MIME Sniffing §7, the CORB gate and the renderer registry are the trusted zone's (host/), since
   none is what a flow needs mid-execution and the registry arbitrates between renderers of different origins. */
const ENTRY_SMOKE = join(HOST, "test_forced.c");
/* The smoke entry's own units: the rows' shared half and each document's rows (fixture/<doc>.c), which register
   themselves with test_forced.c's table, so they link into the smoke program and never into the ABI program. */
/* A component's unit test is `<component>_unittest.c` beside the component (Chromium's foo_unittest.cc beside
   foo.cc), under solver/, browser/ or engine/qjs's own top level: the smoke program's main runs it, so it is one of
   these units and the shared sources below leave it out of the ABI program. */
const isUnittest = (p) => p.endsWith("_unittest.c");
const UNITTESTS = [...walkC(join(HOST, "solver")), ...walkC(join(HOST, "browser")),
                   ...readdirSync(QJS).filter(isUnittest).sort().map((f) => join(QJS, f))].filter(isUnittest);
const SMOKE_UNITS = [join(HOST, "test_forced_rows.c"), ...walkC(join(HOST, "fixture")), ...UNITTESTS];
const ENTRY_ABI   = join(HOST, "main.c");
/* The native program's engine process for the native host (`--type=engine`); it compiles to nothing in WASM. */
const ENTRY_ENGINE_PROCESS = join(HOST, "engine_process.c");

/* THE HEADER ROOTS THE COMPILER IS GIVEN, DECLARED ONCE. CFLAGS below is BUILT from these rather than spelling
   them again, and `--list-include-roots` reports them, so the compiler, the build and any checker are reading
   one statement.
   Include by FULL path from the host root — a browser component is "core/dom/dom_element.h", a solver component
   "solver/concolic.h" — so a cross-layer include always names its layer and no bare-name shortcut hides one. */
const ENGINE_INCLUDE_ROOTS = [QJS, HOST, join(HOST, "browser"), LEXBOR_INC];
const dashI = (roots) => roots.flatMap((r) => ["-I", r]);
const SHARED_SOURCES = ["quickjs.c", "libregexp.c", "libunicode.c", "dtoa.c"]
  .map((f) => join(QJS, f))
  .concat([
    /* EVERY BROWSER AND SOLVER SOURCE, WALKED — not a hand-picked list. The list that stood here named each
       component with a comment, and it was wrong in the way a hand list always becomes wrong: a component
       added and not added to it is simply NOT IN THE ENGINE. remote_object.c is what proved it — the file
       existed, compiled, was tested through the WPT runner (which walks the tree, and has for exactly this
       reason) and did not link into the shipped wasm, because one place knew about it and the other did not.
       The failure was a link error here, which is the lucky version; the unlucky version is a component whose
       symbols happen to be unreferenced and which silently ships absent.
       ORDER IS STABLE (sorted), so a build is reproducible and a diff of this list is a diff of the tree. */
    ...walkC(join(HOST, "solver")).filter((p) => !isUnittest(p)),
    ...walkC(join(HOST, "browser")).filter((p) => !isUnittest(p)),
    ...walkC(join(LEXBOR_SRC, "lexbor")),
  ]);
/* THE PATHS EVERY PROGRAM THIS FILE BUILDS IS COMPILED FROM, DECLARED ONCE, because it is what BOTH build
   stamps claim about their artifact and one fact spelled at two call sites is two chances to disagree — which
   is not hypothetical here: these two literals differed by `engine/lexbor` for as long as the wasm stamp
   existed, and the site that omitted it is the one that gates the INSTALL.
   IT IS ONE CONSTANT BECAUSE THE TWO LINKS COMPILE ONE SOURCE SET AND DIFFER ONLY IN TOOLCHAIN: SHARED_SOURCES
   and both entries are `engine/qjs`, `engine/host` and `engine/lexbor/source`. The day a program here compiles something
   these three paths do not hold, this splits into two constants and each says what it is for; until then a
   second literal is the drift and not the flexibility.
   not the whole tree, for gate_revision.mjs's own reason: another agent's driver edit is not a reason to
   distrust a JS-engine number. */
const STAMP_CONE = ["engine/host", "engine/qjs", "engine/lexbor"];

/* WHAT THE PROGRAM IS — BOTH entries, because both are compiled and both are linked. This used to be whichever
   single entry the `abi` argument selected, and that argument is gone: it chose which of the two programs a run
   produced, and a run now produces both, so nothing is left for it to select. a consumer of this list that
   saw one entry would have checked half the program. */
/* DEDUPED, because a consumer reads this list to decide what to analyse and a file named twice is a unit
   analysed twice. The `new Set` earned itself when core/mime/mime_type.c was in two programs and one
   file; it stays because the property it guarantees is about this list and not about how many programs
   happen to exist. */
const sources = [...new Set(SHARED_SOURCES.concat([ENTRY_SMOKE, ...SMOKE_UNITS, ENTRY_ABI, ENTRY_ENGINE_PROCESS]))];

/* WHAT THE PROGRAM IS, asked rather than copied: a consumer that kept its own copy of this list would drift
   from what compiles, and a checker that covers a fraction of the program is believed when it reads zero. */
if (LIST_SOURCES) {
  console.log(sources.join("\n"));
  process.exit(0);
}
if (LIST_SMOKE_SOURCES) {
  console.log([ENTRY_SMOKE, ...SMOKE_UNITS].join("\n"));
  process.exit(0);
}

/* THE HEADER ROOTS, PER SOURCE SET, EMITTED FROM THE ONE PLACE THAT HANDS THEM TO THE COMPILER. There is one
   set today and the shape is still a LIST OF SETS, which is not hedging: a set is a compiler invocation with
   its own `-I` list, so the day a second program exists again the answer is one more entry rather than a
   reader that has to learn a new shape — and a flat union, which is what a single set collapses to if anyone
   "simplifies" it, would answer "fine" to a unit including a header its own compiler is never given, which is
   exactly the include the consumer of this manifest exists to catch.
   The roots are repo-relative because the consumer resolves them against a git revision rather than a path on
   this disk, and they are derived from the same CFLAGS array the link uses rather than restated — this file
   may not hold a second copy either, or it becomes the thing it is fixing. */
if (LIST_INCLUDE_ROOTS) {
  const rel = (p) => relative(ROOT, p).split(sep).join("/");
  console.log(JSON.stringify([
    { name: "engine", roots: ENGINE_INCLUDE_ROOTS.map(rel), sources: sources.map(rel) },
  ], null, 1));
  process.exit(0);
}

/* TAKEN AND SAID HERE: after BOTH question-answering modes have exited — a list with a revision block in front
   of it is not a list, and `--list-include-roots` emits JSON a consumer parses — and before the first compiler
   runs. Both halves matter. Taken early, so the end-of-build re-ask can tell whether the tree moved WHILE the
   reads were happening. Said early, so a build that dies before `report()` — an unhandled throw, a kill, a
   full disk — still names the tree it was reading. The block is printed again in the summary because that is
   the end a reader pastes. */
const REVISION = gateRevision(["engine/host", "engine/qjs", "engine/build.mjs", "engine/build_targets.mjs",
                                "engine/stage_report.mjs", "engine/gate_revision.mjs"]);
for (const l of revisionLines(REVISION)) console.log(l);

/* ── THE OBJECT CACHE SITS ABOVE EVERY TARGET, BECAUSE IT IS A MECHANISM AND NOT A COMPILE ───────
   THIS SECTION USED TO SIT BELOW THE `native` TARGET, and that is the whole of why the native compile was
   UNCACHED while the emcc half answered "N sources, 0 to compile (rest cached)". `compileAll` is a `function`
   and hoists, so the native branch could always CALL it; the `const`s it reads cannot — OBJDIR, fileHashes,
   depName, depFile, objName and depRecord are the six, every one of them below that branch — so the call threw
   in the TDZ before it did anything. Nothing about the SCHEME was emcc-only, which its own banner below says.
   THE RESIDUAL THAT RECORDED THIS NAMED ONE CANDIDATE SHAPE AND THAT SHAPE IS WRONG, which is kept here
   because its reasoning is what a reader re-derives. It said to move the `native` BRANCH below these
   declarations, and feared one thing in the way: `WASM_TC = toolchain("emcc", requireEmcc(), ...)`, whose loss
   would make `node engine/build.mjs native` need emsdk again. The fear is right and the shape is worse than
   the fear — `abiCheck`'s `process.exit(1)` over a list the native target does not read also stands between
   the two. MOVING A CONSUMER CHANGES
   WHAT STANDS IN FRONT OF IT; MOVING A MECHANISM DOES NOT. So the mechanism moved and the branch did not, and
   the native target reaches exactly the doors it reached before.
   NOTHING COMPILES ABOVE THE BRANCH THAT DECIDES WHAT TO COMPILE, STILL, AND THAT IS READ OFF THIS SECTION
   RATHER THAN ASSERTED ABOUT IT. Every statement between here and the `native` branch DECLARES: four hash
   helpers, two memo containers, a `mkdirSync` of `.work/obj`, and three function bodies. The only process this
   section can spawn is inside `toolchain()`, which asks a compiler for its VERSION and runs only when CALLED.
   The call that needs emsdk is below the branch: `WASM_TC` at the emcc link. It also has to be where it is:
   `CFLAGS` is declared below here, so it could not be evaluated at this point even if emsdk were free.
   AND IT CHANGES NO OBJECT NAME, WHICH IS THE ACCEPTANCE TEST THE BANNER BELOW ALREADY STATES FOR ITSELF.
   Nothing moved here reads anything declared between its old position and this one; an identity is
   (toolchain version string, flag set, source bytes, recorded header bytes) and all four are parameters or
   content. So a warm cache stays warm across this move, and `emcc: N sources, 0 to compile (rest cached)` on
   the first build after it is the test — a full recompile means a name moved and that is a defect in this
   change rather than a cost of it. (THAT PARENTHESIS USED TO READ `A FROZEN snapshot still compiles
   everything ... engine/frozen_snapshot.sh gives each snapshot a PRIVATE EMPTY engine/.work/obj on purpose,
   and nothing here shares an object across one`, and it is rewritten rather than deleted because a reader who
   re-derives it from the private-objdir rule will re-add it: frozen snapshots now SHARE one store, set through
   `APICLIENT_OBJ_STORE` below, so a frozen build at a revision whose files mostly did not move reports the
   same `0 to compile (rest cached)` every other build does.)
   RETIREMENT: this record goes when every declaration this section holds is a hoisted form, because a call
   from above cannot then throw at all and the ordering stops being a thing anybody has to know. */
/* ── OBJECTS, NAMED BY WHAT PRODUCED THEM ─────────────────────────────────────────────────────────────────────
   AN OBJECT'S FILENAME IS THE HASH OF EVERYTHING THAT DECIDES ITS BYTES: the flags, the toolchain, the source,
   and every header the compiler recorded itself as having read. Nothing below compares a timestamp, so nothing
   below can be wrong about one, and "is this object stale?" stops being a question anyone has to answer
   correctly — a stale object simply has a different NAME from the one being asked for.
   WHERE THE HEADER LIST COMES FROM IS UNCHANGED AND IS STILL THE POINT: a cache that misses a header edit is
   worse than no cache, because it reports a stale binary as a fresh one, so the list is not hand-rolled —
   clang emits the real one with -MMD and this reads it back. What changed is that the list is HASHED rather
   than stat'd, which is the same guarantee with no clock, no ordering assumption, and no `touch` that costs
   twenty minutes of compiling.
   THE PATH IS NOT THE IDENTITY, AND THAT IS WHY THIS WAS THE PROJECT'S RATE LIMITER. The key used to be the
   source's ABSOLUTE path. §Testing requires a gate to run from a FROZEN SNAPSHOT, so every measured build
   happens in a checkout that has never existed before — and the same file at a new absolute path was a new
   cache entry, so every one of those builds compiled all ~295 translation units from cold. A content name is
   the same name in any checkout at any path, so an obj/ directory copied or shared between snapshots HITS
   exactly when the content genuinely matches, and MISSES exactly when it does not.
   AND MERELY MAKING THE KEY RELATIVE IS THE TRAP, NOT THE FIX: the .d files clang writes record ABSOLUTE header
   paths, so a relative key plus a copied obj/ would resolve every dependency into the DONOR tree — where those
   headers still exist, with older mtimes — and report FRESH for an object compiled against a different tree's
   headers. That is the stale-binary-reported-fresh failure with an extra tree in it. Every dependency is
   therefore RE-ROOTED before it is recorded (`repo:<path-from-the-checkout-root>`); an out-of-tree toolchain
   header keeps its absolute path, because that IS one file for every checkout on this machine; and either way
   it is hashed by CONTENT, so which tree it was read from cannot matter. */
/* WHERE THE STORE LIVES IS A POLICY INPUT, AND SHARING ONE ACROSS FROZEN SNAPSHOTS IS WHAT THE CONTENT NAME
   ABOVE WAS ALWAYS FOR — the paragraph above says so in its own words ("an obj/ directory copied or shared
   between snapshots HITS exactly when the content genuinely matches, and MISSES exactly when it does not") and
   there was no second VALUE for the path to make it reachable. `engine/frozen_snapshot.sh` sets this; nothing
   else does, so an unset or EMPTY value is today's answer at today's path and every working-tree build is
   byte-identical across this change.
   THE RETIRED ARGUMENT, KEPT BECAUSE A READER WHO RE-DERIVES IT WILL RE-ADD IT. A shared store was refused, by
   that script and by the banner at the top of this section, on the ground that "the build reads objects
   compiled from other revisions and writes its own back for the next snapshot to read, which is the one input
   still moving under a gate whose entire product is a number belonging to a revision". That is TRUE and was
   DECISIVE under an MTIME cache, which is what stood there when it was written and which could report FRESH
   for an object compiled against another tree's headers — the recorded incident being 13498 objects in an
   836 MB directory symlinked into every frozen build of a session, found only when a commit changed a STRUCT
   SIZE. It does not reach a CONTENT name: `<id>.o` existing means some compile, with this compiler's version
   text and this flag set, over a source and headers whose bytes hash to `id`, produced it — so an object "from
   another revision" is either BYTE-IDENTICAL to the one this revision would emit, inputs being equal, or it
   has a DIFFERENT NAME and this build cannot reach it. There is no third case, and the struct-size incident is
   the first one: edit `idl_args.h` and its bytes hash differently, so every object that read it is renamed.
   WHAT A SHARED STORE RESTS ON THAT NOTHING ELSE ASSERTS IS THAT NO SNAPSHOT-VARYING PATH REACHES `flagId`, and
   it holds by construction rather than by a check. `unroot` removes ROOT and EMSDK; a snapshot IS a tree and
   ROOT is its top, so every path that differs between two snapshots is ROOT-prefixed and goes. Read for both
   toolchains: emcc's four `-I` roots and its `-ffile-prefix-map` are ROOT-relative, the native dialect's four
   are the same four AND `NATIVE_CFLAGS` now carries the same `-ffile-prefix-map` for the reason stated there,
   which `unroot` collapses identically, and neither list holds another absolute path; the shared identity in `engine/obj_store.mjs`
   drops the one line of a version string that carries one — THAT CLAUSE READ ``toolchain()` drops'' until the
   identity moved there, and the drop is the same drop at a different address, which is the kind of detail a
   reader checks by opening the file the sentence names.
   The store also holds the corpus runners' lexbor archive, `liblexbor_static-<id>.a`, named by
   `engine/lexbor_source.mjs` with its own `-I` paths collapsed the same way; the argument is at that file,
   beside the name it is about. NO NON-VACUOUS ASSERT IS AVAILABLE HERE AND THAT IS WORTH SAYING RATHER THAN WRITING
   A VACUOUS ONE: "the unrooted text holds no ROOT" is true of `unroot`'s own output by definition, and the wider
   predicate — "holds no absolute path" — would FIRE ON A CORRECT FLAG, because an out-of-tree toolchain header
   is one file for every checkout on this machine and the paragraph above keeps its absolute path deliberately.
   WHAT THIS DOES NOT CHANGE IS WHAT IS COMPILED. The flag set, the toolchain, the source set and the recorded
   header list are the same four things they were, and none of them is this path; a number therefore still
   belongs to the revision the snapshot's own `revision` line names, and the artifact a shared store builds is
   the artifact a cold one would have built.
   IT IS SAFE TO EVICT FROM FOR THE SAME REASON IT IS SAFE TO SHARE: a name is a FACT about an input set, so a
   missing object is a MISS and a miss is a recompile. No deletion from this directory can produce a wrong
   answer, which is what makes any eviction policy admissible over it — see that script's reclaim loop, which
   is the one place that decides when the device is short.
   PRINTED, because "0 to compile (rest cached)" is unreadable without it: two builds reporting that line from
   two different stores are indistinguishable in a log, which is the reason the banner below already names the
   TOOLCHAIN on the same line.

   RESIDUAL — THE KEY DOES NOT COVER SYSTEM HEADERS, AND A SHARED STORE IS WHERE THAT STOPS BEING FREE.
   WHAT IS NOT COVERED: `-MMD` at the compile below is `-MD` MINUS SYSTEM HEADERS, so what a translation unit
   read from /usr/include is in no object's name. A libc or kernel-header upgrade IN PLACE therefore invalidates
   nothing and every object that read those headers stays reachable by name. A TOOLCHAIN upgrade is covered and
   is a different thing: `toolchain()` hashes the compiler's own `--version` text, so a new clang or a new emsdk
   renames every object it would emit. This was already true of a per-tree store and cost one tree one stale
   compile; a store shared by every snapshot on the machine spreads the same stale object to every one of them,
   which is why it is named HERE rather than left where it was.
   WHAT THE NEXT DIFF BUILDS, and there are two shapes with different prices. `-MD` in place of `-MMD` closes it
   exactly, and its cost is read in the identity pass rather than in the compile: `contentId` would hash every
   system header each unit recorded, which widens the unique-file set `fileHashes` reads — the one cost control
   this section has — by the whole libc header surface. A STORE GENERATION folded into `flagId` closes it
   approximately for one hash of a cheap string: the system triple plus the libc build id, which renames every
   object once per upgrade instead of reading a header per build. The second is the one to prefer if the first
   measures badly, and which it is is a measurement rather than an argument.
   HOW ITS ABSENCE WOULD SHOW: a build reports every unit cached across a change to the machine's own C library,
   and the program it links is not the program a build with an emptied store at the same revision links. The
   observation is that pair — same revision, one run against the standing store and one against an empty
   directory — differing in the linked binary, which is a comparison anybody can make and which names no header
   and no translation unit.

   RESIDUAL — MET, AND KEPT RATHER THAN DELETED BECAUSE A READER WHO MEETS A NATIVE ABORT NAMING A FOREIGN
   SNAPSHOT WILL RE-DERIVE THE GAP AND NOT THIS RECORD OF IT. The flag this names is in `NATIVE_CFLAGS`, with
   the measurement and a two-sided control at that site. ITS OWN `HOW ITS ABSENCE WOULD SHOW` CLAUSE IS WHAT
   FIRED, which is the part worth copying: the observation it named — a `@WHY` whose directory prefix is a
   snapshot OTHER than the one the run's `act` line names — was found by a reader scoring an unrelated
   prediction, needing no knowledge of which assertion fired and no instrument at all. An absence clause stated
   as an OBSERVATION rather than as an instance is the one of the three that keeps working. AND THE DEFERRAL
   REASON BELOW IS SPENT: the controlled pair it protected has been run and scored, so a full native recompile
   is no longer ambiguous with a key that moved. The retired text follows.
   WHAT WAS NOT COVERED: `CFLAGS` carries `-ffile-prefix-map=<ROOT>/=` and `NATIVE_CFLAGS` carries no such flag.
   Every source reaches both compilers by ABSOLUTE path, and clang expands `__FILE__` to the path as it was
   written on the command line (measured directly, and measured rewritten under `-ffile-prefix-map`), while
   `check.h` emits `__FILE__` verbatim into the `@WHY` every DCHECK and DFAIL prints. A native object shared
   between two snapshots is therefore a CORRECT compile of the right inputs whose aborts name the directory of
   the snapshot that compiled it. The emcc half is unaffected, and its own flag's paragraph already claims
   exactly this property for itself and names sharing as what it is for.
   WHAT THE NEXT DIFF BUILDS: `-ffile-prefix-map=` + ROOT + `/=` in `NATIVE_CFLAGS`, which makes a native object
   path-independent on the same terms as an emcc one. Its cost is that the flag is part of `flagId`, so every
   native object is RENAMED once and one native compile is cold — which is why it is not in this diff: it would
   land inside the controlled pair that scores the shared store and make a full native recompile there
   indistinguishable from a key that moved, which is the one reading that pair exists to produce.
   HOW ITS ABSENCE WOULD SHOW: a `@WHY` from a native binary names a `file` whose directory prefix is a snapshot
   path OTHER than the one the run's own `act` line names. The observation is the comparison of those two
   strings; it needs no knowledge of which assertion fired, and it is available in any log that holds both. */
/* The resolution is `engine/obj_store.mjs`'s and not this file's, because `engine/lexbor_source.mjs` caches
   an archive too, and two programs deciding independently what a cached artifact was built from drift.
   THE CALLER IS TOLD WHICH STORE IT GOT rather than re-reading the environment, because a second read of one
   variable is a second answer to one question — and here the two answers would be the banner and the
   behaviour. */
const OBJ_STORE = objStore(ENGINE);
/* The pinned ICU4C the Intl host links (engine/icu.mjs) for `target`, with the archive of the host's C++ units over
   its C++ API first in link order (engine/icu_binding.mjs), built on a miss. A compile reads its headers
   through `.work/icu-<target>`, linked here to the pinned tree, so the include flag and each header's dependency
   name are one path in every build and an object's name stays a content name. */
const icuHome = (name) => join(WORK, "icu-" + name);
async function icuTree(target) {
  const tree = await icuLinked(OBJ_STORE, target);
  rmSync(icuHome(target.name), { force: true });
  symlinkSync(dirname(tree.include), icuHome(target.name));
  return tree;
}
/* The pinned Wuffs the image decoder and the compression checksums link (engine/wuffs.mjs) for `target` (an ICU
   target), read through `.work/wuffs-<target>` for the same reason. */
const wuffsHome = (name) => join(WORK, "wuffs-" + name);
function wuffsTree(target) {
  const tree = wuffs(OBJ_STORE, target);
  rmSync(wuffsHome(target.name), { force: true });
  symlinkSync(dirname(tree.include), wuffsHome(target.name));
  return tree;
}
/* The pinned libwebp the image decoder links for WebP (engine/libwebp.mjs), read through `.work/libwebp-<target>`. */
const webpHome = (name) => join(WORK, "libwebp-" + name);
function webpTree(target) {
  const tree = libwebp(OBJ_STORE, target);
  rmSync(webpHome(target.name), { force: true });
  symlinkSync(dirname(tree.include), webpHome(target.name));
  return tree;
}
/* The pinned HarfBuzz the text shaper links (engine/harfbuzz.mjs) for `target`, compiled against `icu`, the ICU
   tree icuTree answered for the same target; read through `.work/harfbuzz-<target>` for the same reason. */
const harfbuzzHome = (name) => join(WORK, "harfbuzz-" + name);
async function harfbuzzTree(target, icu) {
  const tree = await harfbuzz(OBJ_STORE, target, icu);
  rmSync(harfbuzzHome(target.name), { force: true });
  symlinkSync(dirname(tree.include), harfbuzzHome(target.name));
  return tree;
}
/* The pinned libjpeg-turbo the image decoder links for JPEG (engine/libjpeg_turbo.mjs), read through
   `.work/libjpeg-turbo-<target>`. */
const jpegHome = (name) => join(WORK, "libjpeg-turbo-" + name);
function jpegTree(target) {
  const tree = libjpegTurbo(OBJ_STORE, target);
  rmSync(jpegHome(target.name), { force: true });
  symlinkSync(dirname(tree.include), jpegHome(target.name));
  return tree;
}
/* The pinned libpng, over Chromium's zlib, the image decoder links for PNG (engine/libpng.mjs), read through
   `.work/libpng-<target>`, and that zlib's headers through `.work/zlib-<target>`. */
const pngHome = (name) => join(WORK, "libpng-" + name);
const zlibHome = (name) => join(WORK, "zlib-" + name);
function pngTree(target) {
  const tree = libpng(OBJ_STORE, target);
  rmSync(pngHome(target.name), { force: true });
  symlinkSync(dirname(tree.include), pngHome(target.name));
  rmSync(zlibHome(target.name), { force: true });
  symlinkSync(dirname(tree.zlibInclude), zlibHome(target.name));
  return tree;
}
/* The pinned skcms the image decoder converts an embedded colour profile with (engine/skcms.mjs), read through
   `.work/skcms-<target>`. */
const skcmsHome = (name) => join(WORK, "skcms-" + name);
function skcmsTree(target) {
  const tree = skcms(OBJ_STORE, target);
  rmSync(skcmsHome(target.name), { force: true });
  symlinkSync(dirname(tree.include), skcmsHome(target.name));
  return tree;
}
const OBJDIR = OBJ_STORE.dir;
console.log("[build] objects  " + OBJDIR +
            (OBJ_STORE.shared ? "  (APICLIENT_OBJ_STORE — shared; a name is a fact about an input set, so a " +
                                "hit is this revision's object and a miss is a compile)"
                              : "  (this tree's own)"));
/* The store is bounded by a prune at the exit of every build that used it, least recently used first. The cap
   is a policy constant, sized from the shared store on this box: builds wrote 0.3 to 1.5 GB of objects an hour
   and one build's emcc pins held 70 to 100 MB, so 3 GB keeps the last two or so hours of every lane's work warm
   while leaving the rest of the device to snapshots. */
const OBJ_STORE_MAX_BYTES = 3 * 1024 ** 3;
OBJ_STORE.pruneAtExit(OBJ_STORE_MAX_BYTES);
/* THE FLAGS ARE PART OF THE OBJECT'S NAME, NOT A THING THE CACHE COMPARES. The comment above says a cache
   that misses a header edit reports a stale binary as a fresh one; this cache once missed a FLAG edit, which is
   the same defect with a wider blast radius. `CFLAGS` carries `-DAPICLIENT_DEV=0` under `release` and `=1`
   otherwise — the switch that compiles out every DCHECK — and the cache compared only mtimes, so
   `node engine/build.mjs release` after a dev build found every object fresh, relinked the DEV objects, and
   reported a green release build of a program that was never built. That is §Testing's "a number about
   NOTHING" in the build system itself, and it is why release mode had to be verified with `-fsyntax-only`
   rather than by running the target.
   Hashing the flags into the NAME rather than storing them for comparison is what makes the failure
   impossible instead of detected: two flag sets are two files, so neither can masquerade as the other and
   both stay cached across switches. */
/* WHERE THIS TREE HAPPENS TO SIT IS NOT PART OF ANY IDENTITY — the one rule, applied to every string that goes
   into a name. `CFLAGS` carries four absolute `-I` roots and an absolute -ffile-prefix-map, and `emcc -v` names
   an absolute InstalledDir; each of those changes in every frozen snapshot while naming the same headers and
   the same compiler, so leaving any of them in re-creates the absolute-path cache key one level up and every
   snapshot goes cold for a reason that is not about the program.
   Measured rather than assumed: the `-I` roots alone made two checkouts of ONE revision share nothing, and the
   run that seemed to prove the cache worked had in fact only reused its own earlier run in the same tree. */
/* THE TOOLCHAIN IS ASKED FOR ITS VERSION, NOT POINTED AT. The line this replaced hashed the STRING `EMCC` under
   a comment claiming "the compiler binary is in the hash for the same reason a header is" — and it was not:
   emsdk upgrades IN PLACE, so one path names two compilers that emit different objects, and the claim was a
   false statement of exactly the kind a cache comment must not make. `emcc -v` costs ~0.2 s once per build,
   names both the emscripten and the clang commit, and goes through `unroot` like every other string here. */
const unroot = (s) => s.split(EMSDK).join("<emsdk>").split(ROOT).join("<root>");
/* ── A NAMED TOOLCHAIN, WHICH IS THE PARAMETER THIS CACHE WAS ALREADY KEYED ON ────────────────────────────
   Every identity below folds a FLAG ID in — `depRecord`'s name, `contentId`'s name, and therefore every object
   in OBJDIR — and that id is the hash of (a compiler's own version string, a flag set). So this cache has
   always been able to hold TWO toolchains' objects with neither able to masquerade as the other: two flag sets
   are two files, which is the same property the paragraph above credits with making the release/dev mix-up
   impossible rather than merely detected. What there was never a second VALUE for was the key itself — the id
   was one module-scope constant computed from emcc, the compile spawned `requireEmcc()`, and the identity loop
   filled one module-global map, so the ONE thing the design was built to allow was the one thing unreachable.
   SO THIS NAMES A PARAMETER THAT WAS ALREADY THERE AND ADDS NO CAPABILITY, which is also how to check it: the
   wasm toolchain composes its `flagId` from the same two strings in the same order as the constant it
   replaces, so every object name is byte-identical across this change and A WARM CACHE STAYS WARM. The first
   build after it must report `emcc: N sources, 0 to compile (rest cached)`; a full recompile means the id
   moved and every name with it, and that is a defect in this change rather than a cost of it.
   THE ACCEPTANCE TEST TRAVELS WITH THE TOOLCHAIN because "did this report a version" is a different question
   per tool, and a compiler that cannot be identified may not name an object at all — a name that does not
   change when the compiler does is how a stale object is reported fresh, which is the sentence the emcc-only
   spelling already carried and which is owed to every tool that reaches this cache.
   AND WHETHER THE SPAWN GOES THROUGH A SHELL IS THE TOOL'S PROPERTY, SO IT IS THE TOOL'S FIELD — and it is
   not a style question, it decides what the compiler RECEIVES. `emcc` is `emcc.bat` on win32 and a `.bat`
   cannot be spawned without one, which is why `shell: true` has always been on the compile; under a shell the
   argv is re-parsed, so `-DCONFIG_VERSION="native"` arrives as `-DCONFIG_VERSION=native` and the preprocessor
   expands an IDENTIFIER where a string literal belongs. The emcc flag list has no quoted define and has never
   paid for that; the native dialect has exactly one, so clang takes NO shell — which is also the spawn the
   single-invocation native compile has always made. A SHELL IS THEREFORE A FACT ABOUT THE INVOCATION AND NOT
   ABOUT THE EMITTED BYTES, so it is deliberately OUT of `flagId`: it is chosen from the tool, the tool's own
   version string is already hashed, and putting it in would move every existing emcc object name and take a
   warm cache cold for a parameter that cannot distinguish two objects. */
/* AND THE IDENTITY HALF OF THIS IS `engine/obj_store.mjs`'s NOW, WHICH LEAVES THE INVOCATION HALF HERE. The
   split is not a tidy-up: the version spawn, the `InstalledDir` drop, the refusal and the hash are the answer
   to "what is this tool", and the SECOND consumer of a cached archive in this tree needed exactly that answer
   and could not reach it. `cc`, `cwd` and `shell` are how THIS file spawns a compile and nobody else's
   business, so they stay.
   IT CHANGES NO OBJECT NAME, WHICH IS THE ACCEPTANCE TEST THE BANNER ABOVE STATES FOR ITSELF: the moved body
   hashes the same two strings, through the same `unroot`, in the same order, to the same 12 hex characters, so
   `emcc: N sources, 0 to compile (rest cached)` on the first build after this is the test and a full recompile
   is a defect in it rather than a cost of it.
   `unroot` IS PASSED RATHER THAN MOVED, because WHICH absolute prefixes may be collapsed is a claim about what
   two checkouts SHARE at that prefix and only a caller knows: emsdk is one symlinked directory in every frozen
   snapshot, so collapsing it is what makes two snapshots share, and collapsing a prefix they do NOT share
   would be a false hit. Moving it would also have moved `ROOT` and `EMSDK` out of this file, which is one
   layout fact each and is not improved by living somewhere a second file has to import it from. */
function toolchain(name, cc, versionArgv, versionOk, cflags, cwd, shell) {
  return { name, cc, cflags, cwd, shell,
           flagId: toolIdentity(name, cc, versionArgv, versionOk, cflags, unroot) };
}

/* ONE READ PER FILE PER BUILD, NOT PER TRANSLATION UNIT — check.h is in nearly every dependency list and is
   hashed once. That is the whole of the cost control: what gets read is the unique file SET, not the ~2900
   (source, header) pairs that name it. */
const fileHashes = new Map();
function fileHash(abs) {
  if (!fileHashes.has(abs))
    /* ABSENT IS A POSITIVE ANSWER, not a hole to fill: a recorded dependency that is gone means this source has
       no identity in this tree, which the one caller turns into a compile. */
    fileHashes.set(abs, existsSync(abs) ? createHash("sha256").update(readFileSync(abs)).digest("hex") : null);
  return fileHashes.get(abs);
}
const depName = (p) => {
  const abs = resolve(p), r = relative(ROOT, abs);
  return (r && !r.startsWith("..") && !isAbsolute(r)) ? "repo:" + r.split(sep).join("/") : "abs:" + abs;
};
const depFile = (d) => (d.startsWith("repo:") ? join(ROOT, d.slice(5)) : d.slice(4));

/* WHAT CLANG RECORDED IT READ. The first token is the `<object>:` target, which is why it is dropped; every
   remaining token is a real input and the source itself is among them. Sorted, so the name does not depend on
   the order a compiler happened to emit — a reordering would otherwise cost a recompile and nothing else. */
function parseDepFile(dFile) {
  if (!existsSync(dFile)) return null;   /* no recorded deps is not "no deps" — it is no information */
  const toks = readFileSync(dFile, "utf8")
                 .replace(/\\\r?\n/g, " ").trim().split(/\s+/).slice(1).filter(Boolean);
  return toks.length ? [...new Set(toks.map(depName))].sort() : null;
}

/* THE NAME. Null when the list names a file this tree does not have — that is "no identity", and it is never a
   name computed from the shorter list that remains: a name is only ever the hash of a COMPLETE set. */
function contentId(tc, deps) {
  const h = createHash("sha256").update("apiclient-obj-v1\0" + tc.flagId);
  for (const d of deps) {
    const fh = fileHash(depFile(d));
    if (fh === null) return null;
    h.update("\0" + d + "\0" + fh);
  }
  return h.digest("hex");
}
/* A store object this build links is the pin `OBJ_STORE.pin` returns, so a prune between the lookup and the
   link cannot take the object away; null means the store holds no such object, so the source counts as stale. */
const objName = (id) => id + ".o";
const pinObj = (id) => OBJ_STORE.pin(objName(id));

/* THE DEPENDENCY RECORD IS A HINT AND THE OBJECT NAME IS A FACT — the invariant the whole scheme rests on, and
   the answer to "can a stale record produce a false HIT?".
   The record says which files to hash. It is keyed by (source path, flags) because that is what is known BEFORE
   a compile; it can be some other tree's answer; and being wrong makes the computed name MISS.
   The name is written only by `adopt` below, only after a compile that had just observed its OWN COMPLETE
   dependency list. So `<id>.o` existing means: some compile, with these flags and this toolchain, over a source
   and headers whose bytes hash to `id`, produced it — and a compiler's output is a function of exactly those
   inputs, so that object IS the object being asked for. Worked through: a hint that omits a header h2 makes the
   computed name H(src, h1) for a source that really reads {h1, h2}; no compile of that source ever recorded a
   list without h2, so nothing was ever published under that name, and the lookup misses. A wrong hint therefore
   costs a needless recompile and can cost nothing else, which is the only failure mode a memo in a build system
   may have.
   The record's first line is its SUBJECT, checked on read, so a record can never be spent on another source. */
const depRecord = (tc, src) => createHash("sha256")
  .update("apiclient-deps-v1\0" + tc.flagId + "\0" + depName(src)).digest("hex").slice(0, 32) + ".deps";
function recordedDeps(tc, src) {
  const text = OBJ_STORE.readRecord(depRecord(tc, src));
  if (text === null) return null;
  const lines = text.split("\n").filter(Boolean);
  return lines.length > 1 && lines[0] === depName(src) ? lines.slice(1) : null;
}

/* Both entries are compiled every time, because both are LINKED every time. */
const TO_COMPILE = SHARED_SOURCES.concat([ENTRY_SMOKE, ...SMOKE_UNITS, ENTRY_ABI, ENTRY_ENGINE_PROCESS]);
/* The reach program (`node engine/build.mjs native reach`): the dev program with SanitizerCoverage's per-function
   entry flag and its PC table, whose runtime is the recorder. `func` places a flag at each function that survives
   inlining; engine/reach_table.mjs credits an inlined function to the functions DWARF says it was inlined into.
   It is a program of its own, not the dev program instrumented: every instrumented entry tests and sets its flag,
   which retires no opcode but costs each run CPU time, so only the runs that record reach pay it. */
const REACH_RECORDER = join(HOST, "reach_recorder.c");
const REACH_COVERAGE_FLAGS = ["-fsanitize-coverage=func,inline-bool-flag,pc-table"];
/* The reach store the reach program records into, whose layout engine/reach_table.mjs states: APICLIENT_REACH_STORE
   at build time, which engine/frozen_snapshot.sh exports. It is compiled into the recorder alone, so every --doc run
   of the program records wherever it is started and a change of store recompiles one object. A build given no
   store links a program that records nothing. A store inside the checkout is refused, since rows and tables must
   outlive the snapshot whose program wrote them. */
const REACH_STORE = reachStore(process.env.APICLIENT_REACH_STORE);
function reachStore(v) {
  if (v === undefined || v === "") return null;
  const r = relative(ROOT, resolve(v));
  if (!isAbsolute(v) || /["\\\n]/.test(v) || !(r === ".." || r.startsWith(".." + sep)))
    throw new Error("[build] APICLIENT_REACH_STORE is " + JSON.stringify(v) + "; it names an absolute directory " +
                    "outside " + ROOT + " that a C string literal can spell, since the reach program writes its " +
                    "rows there after this tree is gone");
  return resolve(v);
}
/* The reach link's own inputs: a build ID the recorder writes into each row file, and a section script that
   gives __sancov_bools whole pages, so the recorder's MAP_FIXED file mapping replaces flags and nothing else.
   The padding sits outside the output section so __stop___sancov_bools stays the last flag. */
function reachLinkFlags(target) {
  const path = join(OUT, "reach-sections-" + target + ".ld");
  writeFileSync(path, "SECTIONS {\n  __sancov_bools : ALIGN(CONSTANT(MAXPAGESIZE)) { *(__sancov_bools) }\n" +
                      "  . = ALIGN(CONSTANT(MAXPAGESIZE));\n} INSERT AFTER .data;\n");
  return ["-Wl,--build-id=sha1", "-Wl,-T," + path];
}
/* src -> the object that IS this source at this content. Absent means "compile it", and that is also the only
   thing a NEVER-COMPILED source can mean: its header list does not exist until a compile writes one, so there
   is nothing to hash and NO name to invent. Naming it from the source bytes alone is the false hit this whole
   arrangement exists to make impossible — such a name does not change when a header does, so the SECOND build
   would compute the same name and HIT an object compiled against headers that have since been edited. A source
   with no identity is therefore given none: it compiles to a private temporary and is named afterwards. */
/* THE COMPILE, AS A FUNCTION OF A TOOLCHAIN RATHER THAN OF THE ONLY ONE THERE WAS. The three identities this
   reads — `recordedDeps`, `contentId`, `objName` — were already keyed on a flag id; what pinned this to emcc
   was module-scope state rather than anything about the scheme: one global map, one `requireEmcc()` at the
   spawn, one `cwd: QJS`. Each of those is now the toolchain's own, so a second compiler names its objects in
   the same OBJDIR under a different id and neither can answer for the other.
   IT RETURNS THE MAP RATHER THAN FILLING A GLOBAL, which is the half that makes a second caller possible at
   all: a module-global `OBJ_OF` is a single answer to a question that now has two, and `mustObj` reading it
   implicitly is how the second toolchain's link would have been handed the first one's objects — a stale
   object reported fresh with no cache miss anywhere in it, which is the one failure this whole section is
   built to make impossible.
   THE TOOLCHAIN NAMES ITSELF IN THE LINE, for the reason every count in this build states its denominator:
   two compiles reporting "410 sources, 0 to compile" are indistinguishable in a log, and which one was warm
   is exactly the question a reader of this section has. */
async function compileAll(tc, sources) {
  const objOf = new Map();
  const identityT0 = Date.now();
  /* THIS SCAN'S OWN POPULATION, AND IT USED TO BE `fileHashes.size`, WHICH IS A MODULE-SCOPE MEMO `adopt` ALSO
     FILLS. One entry per file a COMPILE's dependency list named, so by the time a SECOND toolchain reaches this
     line the memo is dominated by the FIRST one's compile, and the count on the second line is a fact about the
     first phase. MEASURED on one cold frozen build: emcc printed `over 0 files` (no records existed, so
     `contentId` never ran) and clang printed `over 1117 files` having found ZERO records of its own — that
     figure was emcc's 458 adopts, printed on clang's line, under the banner directly above whose whole argument
     is that two compiles' counts must be distinguishable in a log. It is the shared-memo shape of a count read
     at the wrong MOMENT: every number on this line except that one is this phase's.
     WHAT THIS COUNTS IS WHAT THE RECORDS NAME, not what was hashed — `contentId` returns on the first absent
     file, so the hashes are at most this many — and a cold scan honestly answers 0, because a scan with no
     records to consult is a scan that asked about nothing. */
  const consulted = new Set();
  for (const src of sources) {
    const deps = recordedDeps(tc, src);
    if (deps) for (const d of deps) consulted.add(d);
    const id = deps && contentId(tc, deps);
    const pin = id && pinObj(id);
    if (pin) objOf.set(src, pin);
  }
  const identityMs = Date.now() - identityT0;
  const stale = sources.filter((s) => !objOf.has(s));
  console.log("[build] " + tc.name + ": " + sources.length + " sources, " + stale.length + " to compile" +
              (stale.length < sources.length ? " (rest cached)" : "") +
              " [identity " + identityMs + " ms over " + consulted.size +
              " distinct input(s) named by the records THIS scan read]");

  /* DECLARED OUT HERE BECAUSE THE RETURN CARRIES IT — see the paragraph at the return. */
  let failed = 0;
  if (stale.length) {
    /* IN PARALLEL, bounded by the cores actually present. A cold build is every translation unit in the program
       and the machine is otherwise idle while each one runs. */
    const JOBS = Math.max(1, cpus().length - 1);
    let next = 0, running = 0, tmpSeq = 0;
    await new Promise((done) => {
      const pump = () => {
        while (running < JOBS && next < stale.length) {
          const src = stale[next++];
          /* A PRIVATE TEMPORARY, because the name this object will carry is not known until it has been compiled
             and has said what it read. The pid keeps two concurrent builds out of each other's way; the final
             name they both arrive at is the same one, and arriving there is a rename, which is atomic. */
          const tmp = OBJ_STORE.tmp(String(tmpSeq++));
          running++;
          const p = spawn(tc.cc, [...tc.cflags, "-MMD", "-MF", tmp + ".d", "-c", src, "-o", tmp + ".o"],
                          { stdio: "inherit", shell: tc.shell, cwd: tc.cwd });
          /* THE NAMING, AND IT IS THE ONLY PLACE AN OBJECT EVER GETS A NAME. It runs on a compile that exited 0,
             over the dependency list THAT compile just wrote, so the invariant the lookup rests on holds by
             construction: `<id>.o` exists only where `id` is the hash of a complete, observed input set. Every
             way of not knowing that set is a failure here rather than a shorter hash — a name computed from part
             of the inputs is precisely the stale-object-reported-fresh defect, arrived at from the other end. */
          const adopt = () => {
            const deps = parseDepFile(tmp + ".d");
            if (!deps)
              return "the compiler exited 0 and recorded no dependency list, so this object cannot be named — "
                   + "naming it from its source alone would give it a name that does not change when a header does";
            if (!deps.includes(depName(src))) return "the recorded dependency list does not name the source itself";
            const id = contentId(tc, deps);
            if (!id) return "a file this compile had just read is already gone";
            const pin = OBJ_STORE.publish(tmp + ".o", objName(id));   /* the FACT, published atomically */
            OBJ_STORE.writeRecord(depRecord(tc, src), [depName(src), ...deps].join("\n") + "\n");   /* the HINT */
            rmSync(tmp + ".d", { force: true });
            objOf.set(src, pin);
            return null;
          };
          let settled = false;
          const settle = (why) => {          /* exit and error are not mutually exclusive; the pump must run once */
            if (settled) return;
            settled = true;
            if (why) {
              failed++;
              /* NOTHING HALF-NAMED SURVIVES A FAILURE. A temporary left behind is an object with no identity, and
                 an obj/ directory that accumulates those is a directory whose contents stop meaning anything. */
              rmSync(tmp + ".o", { force: true });
              rmSync(tmp + ".d", { force: true });
              console.error("[build] FAILED " + src + " — " + why);
            }
            running--;
            if (next >= stale.length && running === 0) done();
            else pump();
          };
          p.on("exit", (code) => settle(code === 0 ? adopt() : "compiler exited " + code));
          /* A SPAWN THAT NEVER STARTS MUST BE A FAILED TU, NOT AN UNHANDLED THROW. With no `error` listener node
             raises the event as an exception, so the build died mid-run with no line naming a source — and
             `running--` never ran either, so the promise it was inside could not have settled had the throw been
             caught. Observed twice under fork pressure as `spawn /bin/sh ENOENT`: the machine was saturated, not
             the code wrong, and the build reported neither. That is the loaded-machine defect §Testing names —
             an artifact of HOW it ran presented as a fact about WHAT ran — so it is reported as what it is, with
             the source named. */
          p.on("error", (e) => settle("could not start the compiler: " + e.message));
        }
        if (next >= stale.length && running === 0) done();
      };
      pump();
    });
    if (failed) console.error("[build] " + tc.name + " FAILED — " + failed +
                              " source(s) did not compile");
  }
  /* THE FAILURE IS RETURNED AND NOT EXITED, WHICH IS THE SAME SENTENCE AS `IT RETURNS THE MAP RATHER THAN
     FILLING A GLOBAL` ONE STEP FURTHER. This line was `process.exit(1)`, and with a SECOND caller that is a
     door in front of every stage behind it — the exact defect `nativeProgram` already states in capitals
     about its own link ("A STAGE RATHER THAN A `process.exit`"), and the one the `cold` target paid for when a
     `report()` made the native run unreachable. A function that both compiles and DECIDES what a failure means
     can only ever mean it one way, so the function reports the count and each caller says what it is worth:
     the emcc link below exits 1 with the identical message it always printed, and the native link turns it
     into a DEFECT stage whose dependents SKIP with that reason.
     THE MESSAGE STAYS HERE rather than moving to the callers, because it is the one fact that is the same for
     both of them — which toolchain, and how many sources. What differs is what happens NEXT, and that is
     exactly what moved. */
  return { objs: objOf, failed };
}

/* The native program, and the sanitized builds that are only possible on it.
 *
 *   node engine/build.mjs native            -> the fixture program as a native binary (the memory series)
 *   node engine/build.mjs native leak       -> under LeakSanitizer
 *   node engine/build.mjs native address    -> under AddressSanitizer
 *   node engine/build.mjs native undefined  -> under UndefinedBehaviorSanitizer
 *   … plus `release` for check.h's release exemption (-DAPICLIENT_DEV=0): a DCHECK aborts at the accounting
 *     error before the allocator is asked anything, so a sanitizer answers only with the DCHECKs compiled out.
 *     Its verdict is the smaller claim, so the target name carries the regime into the binary and the label.
 * The wasm32 sanitizer link could not hold this fixture's frontier, which is why sanitizers live here. */
/* ── THE VERDICT HOST'S PROGRAM, BUILT ONCE AND CALLED FROM BOTH TARGETS ──────────────────────────────────
   This body used to be inline in the `native` target and is now a function because the DEFAULT build calls it
   too: the build's verdict belongs to the host whose cooperative slice no wall clock ends, and
   until this call existed the default build compiled no native program at all. A SECOND native build path
   beside this one would be the dual system this project forbids, so there is exactly one and both targets
   take it - the `native` target with its sanitizer kind, the default build with `none`.
   IT IS A `function` DECLARATION AND THAT IS LOAD-BEARING RATHER THAN STYLE. Declarations hoist, so the same
   body is callable from the `native` branch and from the default build's stage list far below it, and the same
   is true of `mustObj`, which this body now calls from above its own declaration. What does NOT hoist is a
   `const`, and that is the whole of why the native compile was uncached until the object cache was moved ABOVE
   this function - see that section's placement paragraph, which names the six it reads. Every `const` THIS
   body reads (QUIET_WARNINGS, QJS, HOST, OUT, LEXBOR_INC, TO_COMPILE, ROOT, ENGINE) is initialised before
   either call site. That ordering is the trap this file has already recorded twice - a `const` moved below its
   reader, and one moved inside the function that read it, neither of which `node --check` can see - so it is
   stated here rather than left to be rediscovered.
   IT SPAWNS NO EMSCRIPTEN ANYTHING, which the `native` target depends on and the default build does not care
   about: the compile is clang, so the invariant the paragraph below
   the `native` branch states - NOTHING COMPILES ABOVE THE BRANCH THAT DECIDES WHAT TO COMPILE - is untouched.
   `compileAll` does not change that either: it spawns `tc.cc`, and this toolchain's `cc` is clang.
   THE RESIDUAL THAT STOOD HERE - THE COMPILE IS UNCACHED WHERE THE WASM ONE IS NOT - IS BUILT AND GONE, and
   its STATED BLOCKER was wrong in the direction that costs the most, which is why the wrong half is kept. It
   said the next diff needed the `native` BRANCH moved below the cache's declarations and could not pay for
   what that cost: `WASM_TC = toolchain("emcc", requireEmcc(), ...)`, and with it emsdk for a target that
   spawns no emscripten. The fear was right and the shape was worse than the fear - `abiCheck` exits 1 over a
   list this target does not read - so moving the branch would have bought the emsdk dependency back and put a
   new door in front of
   every stage behind it. WHAT IT NEVER ASKED IS WHICH SIDE OF THE PAIR HAD TO MOVE. A mechanism has no doors
   and no toolchain of its own; a consumer has both. Moving the MECHANISM above the branch costs nothing at
   all, and the one line in it that needs emsdk stays at the emcc link. The method, not the clause, is the
   finding: a next-diff clause that names a MOVE should say which of the two things moves and why that one. */
/* WHERE THE SANITIZER RUNTIME COMES FROM, ASKED OF THE COMPILER RATHER THAN ASSUMED.
   `-fsanitize=address` is TWO things — instrumentation the compiler emits, and a RUNTIME LIBRARY the driver
   links — and an installation can carry the first without the second. This one does: clang instruments every
   source correctly and then dies at the link with `cannot find .../libclang_rt.asan-x86_64.a`, because the box
   has llvm-18's compiler and not its compiler-rt sanitizer runtimes. Measured, that failure reproduces
   BYTE-IDENTICALLY on a one-line program, so it is the installation and never this tree.
   THE RUNTIME IS THE ONLY HALF THAT MOVES, AND THE COMPILER STAYING clang IS NOT A PREFERENCE. engine/
   test262.mjs, engine/features.mjs and engine/v8mjsunit.mjs each record that a gate on gcc "certifies a
   translation of these sources that nothing runs", and that this tree has already paid for it — quickjs-step.h
   keeps three struct tags at file scope because "gcc -w hid all three; the project's clang build does not",
   and CLAUDE.md records the harder instance, a data pointer in JSCFunctionType passing at -O0 and segfaulting
   a whole directory at -O1. A memory instrument aimed at a defect in the CLANG-built engine may not be compiled
   by another compiler: it would be green through a miscompile that ships and red on one that does not, which is
   the phantom those three files name. So clang INSTRUMENTS and gcc's libsanitizer SERVES.
   THAT PAIRING IS MEASURED, NOT ASSUMED: the two are one upstream codebase behind a versioned interface, every
   one of the 47 `__asan_*` symbols clang-18 emits for the real engine/qjs/quickjs.c is exported by this box's
   libasan (negative control: an invented symbol reports missing), both sides carry the same
   `__asan_version_mismatch_check_v8` token, and a heap-buffer-overflow under this target's own
   `-O1 -fno-omit-frame-pointer` produces a correct symbolized report. Every way the pairing can be wrong is
   LOUD: a symbol gcc lacks is an undefined reference at the link, and a version skew is what that token aborts
   on. THE PATH IS DERIVED AND NEVER WRITTEN DOWN — `clang -print-file-name=libasan.so` answers out of the GCC
   installation clang ITSELF detected, so no `/usr/lib/gcc/x86_64-linux-gnu/13`, a path with a VERSION in it,
   enters this file; the absence signal is the driver's own, which echoes the BARE NAME back for a file it
   cannot find. clang's OWN runtime is preferred wherever it exists, so a box carrying compiler-rt links exactly
   what it linked before this function was written. That is ROUTING and not a fallback by §C-stack's test:
   delete either runtime and "where does the runtime come from" still has to be answered by the other.
   SHARED AND NOT STATIC, WHICH WAS MEASURED RATHER THAN CHOSEN. The static form (libasan.a + a preinit object)
   links and reports for `address` and is BROKEN for `leak` — it dies inside LeakSanitizer's own startup with
   `CHECK failed: lsan_interceptors.cpp:82 "((!lsan_init_is_running)) != (0)"` and exits 23, which is the SAME
   code a real leak report exits with, so a reader taking the status instead of the output scores it a pass.
   AND THE SAME PAIRING WAS MEASURED FOR `undefined` BEFORE THAT KIND WAS DECLARED, ON THIS BOX, WITH THE SCOPE
   STATED BECAUSE IT IS NARROWER THAN THE asan ONE. The shape is identical: clang's own compiler-rt directory
   does not exist here (`-print-runtime-dir` names a path that is absent), and
   `clang -print-file-name=libubsan.so` answers out of the GCC installation clang itself detected, so the second
   arm resolves and `-fno-sanitize-link-runtime` + that `.so` links. What was checked: this box's libubsan
   exports 28 distinct `__ubsan_handle_*` base names, which covers the whole C surface of the `undefined` group
   — alignment, `builtin`, out-of-bounds, divrem, float-cast, function-type, the four integer overflows,
   `load_invalid_value` (which is how an out-of-range enum and `_Bool` arrive), missing-return, nonnull,
   pointer-overflow, shift, `builtin_unreachable`, vla-bound, and `type_mismatch_v1` (which is how a null
   dereference arrives). A program exercising ten of them referenced ten `*_abort` variants and every one was
   SERVED, with an invented name as the negative control reporting MISSING; the link then succeeded and produced
   correct `runtime error:` reports with no `LD_LIBRARY_PATH`.
   THERE IS NO VERSION TOKEN ON THIS SIDE, which is a difference and not a gap: asan carries
   `__asan_version_mismatch_check_v8` and the ubsan ABI is the handler set itself, so a skew is an undefined
   reference at the link rather than a runtime abort. Both are LOUD, which is the property that matters.
   NAMED RESIDUAL — THE SYMBOL SUBSET IS VERIFIED OVER ONE TRANSLATION UNIT AND NOT OVER THE PROGRAM, AND FOR
   `undefined` NOT EVEN OVER ONE OF THIS PROGRAM'S.
   WHAT IS NOT COVERED: the 47-symbol asan check was taken over quickjs.c, the largest TU, and the other sources
   may reference an interface symbol it does not; the ubsan check above was taken over a PURPOSE-BUILT program
   and not over any source this build compiles, so it establishes that the two halves pair and not that this
   engine's own arithmetic references nothing further. WHAT THE NEXT DIFF BUILDS: nothing — the link is that
   check, and it runs on every invocation of this target. HOW ITS ABSENCE WOULD SHOW: this target fails with an
   undefined reference to a `__asan_*`/`__lsan_*`/`__ubsan_*` name that is absent from
   `nm -D --defined-only $(clang -print-file-name=lib<asan|ubsan>.so)`. */
function sanitizerRuntime(kind) {
  /* A KIND WITH NO ROW IS A CALLER THAT INVENTED ONE, AND IT MAY NOT BE ANSWERED WITH A DEFAULT: the ternary
     this replaced answered `asan` for every unknown value, which is a plausible datum where an abort belongs.
     The argv read derives its vocabulary from this table, so the only way to get here is a direct call. */
  if (!SAN_KIND[kind])
    throw new Error(`[build] sanitizerRuntime was asked for the sanitizer kind ${JSON.stringify(kind)}, which ` +
                    `SAN_KIND does not declare. The declared kinds are ` + Object.keys(SAN_KIND).join(", ") +
                    `, and "none" asks nothing and must not reach here.`);
  const lib = SAN_KIND[kind].lib;
  const ask = (a) => (spawnSync("clang", a, { encoding: "utf8" }).stdout || "").trim();
  const ownDir = ask(["-print-runtime-dir"]);
  if (ownDir && existsSync(ownDir) && readdirSync(ownDir).some((f) => f.startsWith("libclang_rt." + lib)))
    return { flags: [], libs: [], how: "clang's own compiler-rt in " + ownDir };
  const soname = "lib" + lib + ".so";
  const so = ask(["-print-file-name=" + soname]);
  if (so && so !== soname && existsSync(so))
    return { flags: ["-fno-sanitize-link-runtime"], libs: [so],
             how: "libsanitizer from the GCC installation clang itself reports: " + so };
  /* A TOOL THAT IS NOT INSTALLED AND A TOOL THAT FAILED ARE DIFFERENT FACTS — the same rule the compile arm
     below states. This one names BOTH places that were asked and what each answered, because "cannot find
     libclang_rt.asan-x86_64.a" alone sends its reader hunting a path rather than installing a package. */
  return { flags: null, libs: null,
           why: "no " + lib + " runtime anywhere clang looks — its own runtime dir is "
                + (ownDir ? ownDir + (existsSync(ownDir) ? " (present, no libclang_rt." + lib + ")" : " (absent)")
                          : "unreported")
                + ", and `clang -print-file-name=" + soname + "` answered `" + so + "` (a bare name means not "
                + "found). Install llvm's compiler-rt or gcc's libsanitizer (Debian/Ubuntu: libclang-rt-dev, "
                + "or " + SAN_KIND[kind].deb + " with gcc installed)." };
}

/* WHAT A STAMP'S `dirty`/`unasked` PAIR SAYS, IN ONE PLACE, BECAUSE BOTH STAMP SITES SAY IT. The wasm install
   gate below turns this answer into a DECISION — `null` installs, anything else refuses — and the native link
   below puts it in the line that names the binary. The words are ONE fact, and two spellings of one fact are two
   chances to disagree: the hand-copied-list defect this file warns about at NATIVE_DIALECT, in the diagnostic a
   reader acts on rather than in a flag list.
   THE THREE ANSWERS ARE KEPT APART FOR gate_revision.mjs's OWN STATED REASON: a tree that could not be ASKED
   has an empty `dirty`, so folding `unasked` into it would publish the strongest claim a build can make — this
   artifact is a build of a clean revision — out of the one state in which it knows nothing. `null` means asked
   and nothing differs, and it is the only value either caller may read as clean. */
function coneReading(rev) {
  return rev.dirty.length   ? rev.dirty.length + " dirty path(s) in the compiled cone: "
                              + rev.dirty.map((d) => d.trim()).join(", ")
       : rev.unasked.length ? rev.unasked.length + " path(s) this tree could not be asked about: "
                              + rev.unasked.map((d) => d.trim()).join(", ")
       : null;
}

async function nativeProgram(kind, dev, instrument) {
  /* `instrument` is "reach" for the reach recorder's program (engine/host/reach_recorder.c, coverage on every
     function entry) and "none" otherwise; it is one problem, so it composes with no sanitizer. */
  if (instrument !== "none" && instrument !== "reach")
    throw new Error(`[build] nativeProgram was asked for the instrumentation ${JSON.stringify(instrument)}; it is ` +
                    `"none" or "reach", and every caller states it.`);
  if (instrument === "reach" && kind !== "none")
    throw new Error(`[build] the reach program takes no sanitizer, and ${kind} was asked beside it: two ` +
                    `instruments in one program measure neither.`);
  /* THE ASSERTION REGIME IS A PARAMETER OF THE TARGET AND NOT A CONSTANT, and it is REQUIRED AT EVERY CALL
     SITE rather than defaulted. A default would let a caller that never stated it masquerade as one with
     nothing to say, and the value it would silently take is the one whose silence this whole target exists to
     distrust — `report()` one screen up refuses an omitted findings list for exactly that reason.
     THE WORDS ARE check.h's OWN; `audit` is its APICLIENT_DCHECK_AUDIT regime. The emcc CFLAGS below already spell `-DAPICLIENT_DEV=` off a `release`
     argument and say in their own comment that this is the release exemption; one fact answered in two
     vocabularies is the hand-copied-list defect with words instead of flags. */
  if (dev !== "dev" && dev !== "release" && dev !== "audit")
    throw new Error(`[build] nativeProgram was asked for the assertion regime ${JSON.stringify(dev)}. It is ` +
                    `"dev" (every DCHECK live, the forcing function) or "release" (-DAPICLIENT_DEV=0, ` +
                    `check.h's release exemption, so a sanitizer gets to answer where a DCHECK would have ` +
                    `aborted first). Every caller states it: a target whose assertion regime nobody stated is ` +
                    `a program whose silence means nothing.`);
  /* WHAT THIS TARGET IS, NAMED ONCE — because the binary's path, the stage's label and the dialect below are
     ONE fact, and three spellings of one fact are three chances to disagree. A binary that named two different
     programs depending on an argument is this file's own recorded lexbor incident wearing a filename: every
     measurement taken with it is a measurement of a program no invocation describes.
     THE `dev` ARM CONTRIBUTES NOTHING TO THE NAME, DELIBERATELY. `qjs-native-none` and `qjs-native-address`
     stay exactly the paths they have always been, which is what keeps the default build byte-identical and
     what keeps the hardcoded `qjs-native-none` defaults of the drivers that take a binary as argv[1]
     pointing at the program they have always pointed at, so a rename here silently hands them a different
     engine. Suffix the NEW regime, never rename the old one. */
  const target = nativeTarget(kind, dev, instrument);
  const bin = nativeProgramPath(kind, dev, instrument);
  mkdirSync(OUT, { recursive: true });
  
  /* The quiet list and -Werror=implicit-function-declaration are the SHIPPED build's, taken from the
     same place rather than restated, so the sanitized program is the program. */
  const quiet = QUIET_WARNINGS;
  /* THE DIALECT THIS TARGET COMPILES IN, NAMED ONCE, AND IT IS NOW THE COMPILE'S ALONE. The sentence here said
     "both clang invocations below are the SAME target", and it named a POSITION rather than a thing: the second
     invocation it was about was a `-fsyntax-only` gate that the link superseded and that is deleted a few
     screens down. There are two clang spawns again — `compileAll`'s per-translation-unit compile and the link
     — and the dialect reaches only the first, because a link takes OBJECTS and a define is not a link input.
     THE LIST IS THEREFORE ALSO HALF OF THE OBJECT'S NAME, which is what makes it one list rather than two:
     `NATIVE_CFLAGS` below folds it into this toolchain's `flagId`, so two spellings of the dialect would be two
     object sets with no way to say which program a cached object belonged to. The drift it prevents is between
     `dev` and `release`, not between two invocations. */
  const icuNative = await icuTree(ICU_NATIVE);
  const wuffsNative = wuffsTree(ICU_NATIVE);
  const webpNative = webpTree(ICU_NATIVE);
  const harfbuzzNative = await harfbuzzTree(ICU_NATIVE, icuNative);
  const jpegNative = jpegTree(ICU_NATIVE);
  const pngNative = pngTree(ICU_NATIVE);
  const skcmsNative = skcmsTree(ICU_NATIVE);
  const NATIVE_DIALECT = [
    ...quiet,
    "-D_GNU_SOURCE", "-DENABLE_DUMPS", '-DCONFIG_VERSION="native"',
    /* THE ONE TOKEN THIS TARGET'S TWO REGIMES DIFFER IN. It is an interpolation into the ONE list rather than
       a second list beside it, for the reason the paragraph above this array gives: this list is the
       compile's AND the object's name, so a defines list that can be chosen between is two object sets that
       can drift. The cache turns that from a convention into a construction — `-DAPICLIENT_DEV=0` and `=1`
       name different objects, which is the recorded defect that once relinked DEV objects into a green
       `release` build. */
    "-DAPICLIENT_DEV=" + (dev === "release" ? "0" : "1"),
    /* The audit regime is the dev program with each dev-only assert expression a marked region
       (engine/qjs/quickjs-dcheck-audit.h), which engine/dcheckgate.mjs reads. */
    ...(dev === "audit" ? ["-DAPICLIENT_DCHECK_AUDIT=1"] : []),
    "-DENGINE_WASM_ADDRESS_BYTES=" + WASM_ADDRESS_BYTES + "ull",
    "-Werror=implicit-function-declaration",
    "-I" + QJS, "-I" + HOST, "-I" + join(HOST, "browser"), "-I" + LEXBOR_INC,
    "-isystem", join(icuHome(ICU_NATIVE.name), "include"),
    "-isystem", join(wuffsHome(ICU_NATIVE.name), "include"),
    "-isystem", join(webpHome(ICU_NATIVE.name), "include"),
    "-isystem", join(harfbuzzHome(ICU_NATIVE.name), "include"),
    "-isystem", join(jpegHome(ICU_NATIVE.name), "include"),
    "-isystem", join(pngHome(ICU_NATIVE.name), "include"),
    "-isystem", join(zlibHome(ICU_NATIVE.name), "include"),
    "-isystem", join(skcmsHome(ICU_NATIVE.name), "include"),
  ];
  /* THE WORD THIS PROGRAM'S STAMP WILL NAME, READ OFF THE FLAG LIST THAT IS ABOUT TO COMPILE IT AND NOT OFF
     `dev`. The difference is not pedantry: `dev` decides the `-DAPICLIENT_DEV=` token in the array above, so
     reading `dev` a SECOND time at the stamp would be two independent readings of one parameter — the pair that
     drifts the day somebody edits that interpolation — whereas reading the LIST makes the flag the single
     source and the stamp its consequence. A stamp that disagrees with the flags is worse than no stamp at all:
     it is a scored-looking answer to the one question that decides whether an ABSENT ABORT from this binary is
     evidence of anything. It is the same move `WASM_REGIME` makes on CFLAGS, through the same helper.
     TAKEN HERE RATHER THAN AT THE STAMP, for regimeOf's own stated reason: it THROWS, and the stamp is written
     after the link, so a program that cannot say what regime compiled it would otherwise put the whole compile
     between the defect and the diagnosis. */
  const NATIVE_REGIME = regimeOf(NATIVE_DIALECT, "the native program " + target);
  /* THE SANITIZER RUNTIME, RESOLVED BEFORE THE COMPILE SO ITS ABSENCE IS A NAMED VERDICT RATHER THAN A RAW
     LINKER ERROR. `none` asks nothing and is unchanged: the DEFAULT build's verdict host takes this arm, so
     this whole mechanism is unreachable from it. */
  const san = kind === "none" ? { flags: [], libs: [] } : sanitizerRuntime(kind);
  if (san.flags === null) {
    console.error("[build] native " + kind + " FAILED — " + san.why);
    return { bin: null, stage: { label: "native link (" + target + ")", verdict: "FAILED — " + san.why,
                                 code: 1, kind: STAGE_KIND.DEFECT } };
  }
  if (kind !== "none") console.log("[build] " + kind + " sanitizer runtime: " + san.how);
  /* THE INSTRUMENTATION FLAG IS THE COMPILE'S AND THE RUNTIME IS THE LINK'S, WHICH `sanitizerRuntime`'s OWN
     HEADER ALREADY SAYS IN WORDS AND THIS IS THE FIRST LINE THAT HAS HAD TO ACT ON. `-fsanitize=<kind>` is
     what makes the OBJECT different, so it belongs to the compile and therefore to the object's NAME. `flags`
     is `-fno-sanitize-link-runtime` and `libs` is a path to a `.so`: both are answers to "where does the
     runtime come from", which a `-c` compile does not ask and would warn about as an unused argument once per
     translation unit. Splitting them is also what keeps the identity honest in the only direction that
     matters: the kind is IN the object name, so an instrumented object can never be linked into an
     unsanitized program, and a change of RUNTIME cannot invalidate an object it did not change. */
  const SAN_INSTRUMENT = kind === "none" ? []
    : ["-fsanitize=" + kind,
       /* AND THE KINDS THAT RECOVER ARE TOLD NOT TO, WHICH IS WHAT MAKES A FINDING A VERDICT RATHER THAN A LINE
          IN A LOG. `SAN_KIND`'s own paragraph carries the measurement and the reason it is a CODEGEN flag and
          therefore part of the object's name; it is emitted per kind rather than unconditionally so that
          `address` and `leak` keep the exact flag sets — and therefore the exact object names — they had. */
       ...(SAN_KIND[kind].recovers ? ["-fno-sanitize-recover=" + kind] : [])];
  /* THE FLAG LIST THAT COMPILES THIS PROGRAM, WHICH IS ALSO ITS HALF OF THE OBJECT'S NAME. Every token that
     decides the emitted bytes is here and nowhere else: the optimisation and frame-pointer flags, the
     instrumentation, and the dialect (which carries `-DAPICLIENT_DEV=`, so dev and release are two object sets
     that cannot masquerade as each other — the recorded defect that made `release` have to be verified with
     `-fsyntax-only`). What is NOT here is every link input: the archive, the runtime, `-o`, `-lm`, `-lpthread`.
     A link input in a compile identity would take a warm cache cold for a file the objects do not contain. */
  /* The reach program's coverage flags: compile-only, because the clang driver links a sanitizer runtime for
     -fsanitize-coverage at a link and the recorder is that runtime. */
  const REACH_INSTRUMENT = instrument === "reach" ? REACH_COVERAGE_FLAGS : [];
  const CODEGEN = dev === "audit" ? AUDIT_CODEGEN : ["-O1", "-g", "-fno-omit-frame-pointer"];
  const NATIVE_CFLAGS = [...CODEGEN, ...SAN_INSTRUMENT, ...REACH_INSTRUMENT,
    ...NATIVE_DIALECT,
    /* `__FILE__` IS REPO-RELATIVE HERE TOO, AND IT IS THE SHARED STORE THAT MADE THIS LOAD-BEARING RATHER THAN
       TIDY. `CFLAGS` has carried this flag for the emcc half all along; this list did not, and while every
       snapshot compiled its own objects that cost only an ugly path in an abort from a tree that still existed.
       A store shared BETWEEN snapshots turns it into a wrong answer: an object is a CORRECT compile of the right
       inputs whose `__FILE__` names the directory of whichever snapshot compiled it FIRST, so a `@WHY` names a
       tree the run was not in — and, measured, sometimes one that has since been reclaimed.
       MEASURED ON BOTH ARTIFACTS OF ONE SNAPSHOT, which is what makes this a defect rather than an argument:
       `strings` over the wasm artifact answers ZERO absolute snapshot paths against 456 repo-relative ones, and
       over the native binary beside it ~1390 absolute paths naming SIX different snapshots — monotone, each
       snapshot adding its own name to the mosaic, with one of the six no longer on disk. The abort that scored
       the park ladder is the worked example: a run whose `act` line names `snap-coord-main-after-<id>` emitted
       `"at":"/tmp/apiclient-frozen/snap-coord-main-f8cdde7-<id>/engine/host/browser/core/layout/box_tree.c:324"`.
       (A WILDCARD STOOD IN THAT PATH AND CLOSED THIS COMMENT. A snapshot name ends in a hash, so the natural
       way to elide it is a star followed by the separator — which is this comment's own terminator, and the
       parser reported it four lines later as an unexpected colon, nowhere near the cause. The repair then hit
       the identical wall a second time, because DESCRIBING the terminator writes it: prose about a delimiter may
       not spell the delimiter, which is the same self-reference a scan's own markers have. Prose inside C and
       inside a module is COMPILED, so a path in a comment is edited like code and checked like code.)
       THE FLAG IS IN THE COMPILE IDENTITY ON PURPOSE AND COSTS ONE COLD NATIVE COMPILE, ONCE: `unroot` turns
       `<ROOT>` into `<root>` before `flagId` is hashed, so the token is IDENTICAL across snapshots and the
       sharing it protects is not the sharing it breaks. Verified with a two-sided control on this clang rather
       than inferred — one `__FILE__` probe compiled twice from the same path, 3 absolute occurrences and 0
       relative without the flag, 0 and 3 with it.
       SCORED ON TWO FREEZES OF ONE REVISION AGAINST ONE STORE, WHICH IS THE READING THE PARAGRAPH ABOVE
       DEFERRED FOR. First freeze: `clang: 460 sources, 460 to compile` — every native object renamed, exactly
       once, as predicted — beside `emcc: 460 sources, 0 to compile (rest cached)`, which is the ARMED CONTROL
       in the same log: that half's flags did not move, so a warm hit there proves the store was reachable and
       the 460 is the flag rather than a cold store. Second freeze, SAME revision, DIFFERENT snapshot directory:
       `clang: 460 sources, 0 to compile (rest cached)`. The store went 3732 to 4652 entries, which is the 460
       objects and their dependency records. `unroot` holds.
       AND MY OWN PREDICTION OVER-CLAIMED, WHICH IS RECORDED HERE BECAUSE THE ABSOLUTE IS THE PART A READER
       WOULD HAVE REFUTED IN ONE COMMAND. It said a `strings` of the native binary answers ZERO for the snapshot
       prefix. It answers TWO, against 1404 repo-relative paths with an invented path as the negative control at
       zero. Both survivors are `DW_AT_comp_dir` — the DWARF COMPILATION DIRECTORY — and the flag cannot reach
       it by construction: the mapping's prefix is `<ROOT>` plus a separator, and comp_dir is the bare directory
       with nothing after it, so there is no match to make. They carry NO FILENAME, so no `@WHY` can be composed
       out of them and the defect this flag was landed for is closed; what is left is a debug attribute.
       AND THE TWO ARTIFACTS ARE BYTE-IDENTICAL, 54712776 bytes each by `cmp`, WHICH IS WHAT BOUNDS THIS. The
       second snapshot's binary names the FIRST snapshot's directory, because its objects came out of the shared
       store — so comp_dir is a fact about where a cached object was first compiled rather than a per-snapshot
       leak, and the native binary is reproducible across snapshots of one revision PRECISELY BECAUSE the store
       is content-keyed. A reader who greps for an absolute path and finds two has found this.

       RESIDUAL — `DW_AT_comp_dir` NAMES A SNAPSHOT THAT MAY BE GONE, AND THE COST IS gdb RATHER THAN A `@WHY`.
       WHAT IS NOT COVERED: the attribute is the compilation directory of whichever snapshot first compiled the
       cached object, and the reclaim loop sheds snapshots, so a frozen binary can carry a comp_dir no longer on
       disk. gdb resolves a relative `DW_AT_name` against comp_dir, and §Architecture names gdb as the tool for
       a memory crash, so the sources it would open are exactly the ones it cannot find.
       WHAT THE NEXT DIFF BUILDS: `-fdebug-compilation-dir=.` beside the mapping, which clang honours for this
       attribute, and which makes gdb resolve against the directory it is run from — the snapshot root, where
       those relative paths are correct. Its price is the same one this flag just paid: the token is part of
       `flagId`, so every native object is renamed once and one native compile is cold. It is NOT in this diff
       because the pair above is what scores `unroot`, and a second flag landing inside it would make a full
       recompile ambiguous between the two.
       HOW ITS ABSENCE WOULD SHOW: `readelf --debug-dump=info` over a native binary from a surviving snapshot
       reports a `DW_AT_comp_dir` that is not a directory on this disk. The observation is that one string tested
       for existence; it names no translation unit and needs no knowledge of which object was cached. */
    "-ffile-prefix-map=" + ROOT + "/="];
  /* THE SECOND TOOLCHAIN THIS CACHE WAS ALWAYS PARAMETERISED FOR, AND THE FOUR THINGS ITS ARGUMENTS DECIDE.
     NAME: `clang`, so the compile line says which of the two compiles a "0 to compile (rest cached)" belongs
     to — the reason that banner gives for naming the toolchain at all.
     VERSION: `clang --version`, matched loosely on purpose. This box answers `Ubuntu clang version 18.1.3
     (1ubuntu1)`, so an anchored `/^clang version /` would REFUSE every Debian and Ubuntu clang there is and
     `toolchain` turns a refusal into `process.exit(1)` — a version test that cannot pass is a build that
     cannot run. The version TEXT is what goes in the hash, and `toolchain` drops the `InstalledDir` line for
     the reason it states: an absolute path in an identity re-creates the absolute-path cache key one level up
     and takes every frozen snapshot cold. A compiler upgraded IN PLACE therefore renames every object, which
     is the emsdk defect that paragraph records, owed to clang for the same reason.
     CWD: `ROOT`, so the compile's working directory is a fact about the repository rather than about where
     `node` was invoked. Nothing depends on it — every source and every `-I` here is absolute, so the `.d`
     files clang writes name absolute paths and `depName` re-roots them — and that is exactly why it may be
     pinned rather than left to `process.cwd()`.
     SHELL: FALSE, and it is the one argument that would silently change what the compiler receives. The
     dialect carries `-DCONFIG_VERSION="native"`; a shell re-parses the argv and strips those quotes, after
     which the preprocessor expands an identifier where a string literal belongs. The emcc list has no quoted
     define and has always passed `shell: true` for win32's `emcc.bat`. See `toolchain`'s own paragraph. */
  const NATIVE_TC = toolchain("clang", "clang", ["--version"], /clang version [0-9]/, NATIVE_CFLAGS, ROOT,
                              false);
  /* The recorder compiles apart from the rest by one define, the store it writes into. */
  const RECORDER_TC = instrument === "reach"
    ? toolchain("clang (reach recorder)", "clang", ["--version"], /clang version [0-9]/,
                [...NATIVE_CFLAGS, ...(REACH_STORE === null ? [] : ["-DREACH_STORE=\"" + REACH_STORE + "\""])], ROOT,
                false)
    : null;
  /* AND THE COMPILE IS THE CACHED ONE, WHICH IS WHAT THIS WHOLE PARAMETERISATION WAS FOR. It was a single
     `clang` invocation over every source, so the DEFAULT build recompiled the entire program natively on every
     run while the emcc half answered "0 to compile (rest cached)" beside it. One invocation is also SERIAL —
     clang compiles its inputs one after another — where `compileAll` runs `cores - 1` of them at once, so the
     cold case is faster too and the warm case is free.
     THE OBJECTS ARE ASKED FOR BY SOURCE RATHER THAN GLOBBED, through the same `mustObj` the wasm links use, so
     a source that reached this link with no compiled identity is named at the source instead of handed to the
     linker as a shorter list. `TO_COMPILE` is the list BOTH toolchains compile, which is what keeps the two
     programs one source set: it is `SHARED_SOURCES` plus both entries, in that order, which is exactly the
     list this invocation used to spell out for itself. */
  const compile = await compileAll(NATIVE_TC, TO_COMPILE);
  const recorder = instrument === "reach" ? await compileAll(RECORDER_TC, [REACH_RECORDER]) : null;
  if (compile.failed || (recorder !== null && recorder.failed)) {
    const why = (compile.failed + (recorder === null ? 0 : recorder.failed)) + " source(s) did not compile";
    return { bin: null, stage: { label: "native compile (" + target + ")", verdict: "FAILED — " + why,
                                 code: 1, kind: STAGE_KIND.DEFECT } };
  }
  if (dev === "audit") {
    const control = await compileAll(NATIVE_TC, [AUDIT_CONTROL]);
    if (control.failed)
      return { bin: null, stage: { label: "native compile (" + target + ")", verdict: "FAILED — the audit control " +
                                   "did not compile", code: 1, kind: STAGE_KIND.DEFECT } };
    return auditProgram(TO_COMPILE.map((src) => mustObj(compile.objs, src)), mustObj(control.objs, AUDIT_CONTROL),
                        target, bin);
  }
  /* The statics' write guard (solver/static_guard.c), on the dev host with no sanitizer: a script that gathers
     the writable input sections of engine/host/browser, engine/qjs and engine/lexbor into page-aligned
     output sections the guard maps read-only while a flow steps. engine/host/solver and the entries stay out:
     their statics are the scheduler's own session state (frontier, deltas, ledgers), which every flow shares by
     design and which the scheduler writes inside a step on the flows' behalf. The sanitizers keep their own
     SIGSEGV handler and release compiles the guard out. INSERT keeps the default script, and a -T script's input
     assignments are made before the default's, so these objects' sections land here. */
  const objsUnder = (dir) => TO_COMPILE.filter((src) => src.startsWith(dir + sep)).map((src) => mustObj(compile.objs, src));
  const guard = kind === "none" && dev === "dev"
    ? staticGuardScript(target, [{ name: "browser", inputs: objsUnder(join(HOST, "browser")) },
                                 { name: "qjs", inputs: objsUnder(QJS) },
                                 { name: "lexbor", inputs: objsUnder(LEXBOR_SRC) }])
    : [];
  unstampArtifact(bin);
  const cc = spawnSync("clang", [
    ...SAN_INSTRUMENT, ...san.flags, ...guard, ...(instrument === "reach" ? reachLinkFlags(target) : []),
    /* BOTH ENTRIES. `main.c` owns the `qjs_*` ABI and has no `main()`, so it contributes no entry point and
       cannot collide with the fixture's — every other symbol in either file is `static`. What it contributes
       is the ABI ITSELF, which `test_forced.c`'s `--abi` arm is now a host of, so the two are one program:
       run with no arguments it is the fixture, run with `--abi` it drives a document through the same
       `qjs_*` entries the native host calls. (A COUNT stood here and was wrong by one before this line was even
       read — a number in prose that `QJS_ABI` answers is status, and the grep is the authority.)
       THIS SUPERSEDES A COMPILE-ONLY GATE THAT STOOD HERE and is deleted with it rather than kept beside it.
       That gate was `clang -fsyntax-only` over ENTRY_ABI, and its own comment gave the reason it existed:
       §Testing's "A TRANSLATION UNIT NO GATE COMPILES IS OUTSIDE THE GATE, AND THE SHIPPED ENTRY POINT IS THE
       ONE THAT ROTS" — this exact file having stopped compiling across many commits in which every gate was
       green. A LINK is strictly stronger than a syntax check and answers the same question plus the one the
       syntax check explicitly could not: syntax-only "catches a missing #include and a bad declaration and
       catches NOTHING about an undefined symbol", which is the emcc path's own sentence about why it links
       both. And the stage runner carries it further still — the shipped entry is EXECUTED natively, under
       the sanitizers this target exists for, which is what CLAUDE.md means by the engine's home being the
       host with a real sanitizer. Keeping the weaker check beside the stronger one would be a second gate
       whose only possible contribution is to disagree. */
    ...TO_COMPILE.map((src) => mustObj(compile.objs, src)),
    ...(recorder === null ? [] : [mustObj(recorder.objs, REACH_RECORDER)]),
    ...san.libs, "-o", bin,
    ...nativeHostLibs(icuNative, wuffsNative, harfbuzzNative, webpNative, jpegNative, pngNative, skcmsNative),
  ], { stdio: "inherit" });
  /* A STAGE RATHER THAN A `process.exit`, WHICH IS THE ONE THING THAT CHANGED IN MOVING THIS BODY HERE.
     An exit is a door in front of every stage behind it - this file's own recorded lesson, and the reason
     `cold` could not fall through to the native run - and with the DEFAULT build now calling this function
     too, that door would stand in front of the wasm link, both host-layer drives and both source censuses.
     The integer is unchanged: `report()` hands out the deciding stage's own code, so a `native` target whose
     compile fails still exits with exactly what it exited with before. */
  if (cc.status !== 0) {
    /* A TOOL THAT IS NOT INSTALLED AND A TOOL THAT FAILED ARE DIFFERENT FACTS, and only one of them writes a
       status: a spawn that never started answers `status: null` and puts the reason in `error`, so the old
       `rc=` + cc.status printed `rc=null` for a box with no clang on it. engine/lexbor_source.mjs already
       states this rule about the same two tools; it is owed here now that this arm composes a VERDICT a
       reader acts on rather than exiting with a number. */
    const why = cc.error ? "clang could not be run at all (" + (cc.error.code || cc.error.message) + ")"
              : cc.status === null ? "clang died on signal " + cc.signal
              : "rc=" + cc.status;
    console.error("[build] native build FAILED — " + why);
    return { bin: null, stage: { label: "native link (" + target + ")", verdict: "FAILED — " + why,
                                 code: cc.status || 1, kind: STAGE_KIND.DEFECT } };
  }
  /* THE ARTIFACT RECORDS THE REVISION IT WAS BUILT FROM, THROUGH THE SAME HELPER THE WASM LINK CALLS. Until it
     did, this binary was the one artifact of this build that could not say which tree made it, and the cost is
     MEASURED rather than feared: CLAUDE.md §MEASURE-WHAT-THE-SHIPPED-PATH-WRITES records FOUR separate lanes
     declining to take a measurement on the ground that "the artifact carries no build stamp" — and the artifact
     the wasm driver loads was stamped the whole time. What they had looked at was THIS program. Two artifacts of
     one build, one stamped and one not, is the shape that produces that: an instrument answering about one gets
     read as answering about the pipeline. So this is not tidying, it is the reason a whole class of readings got
     refused.
     ON THE SUCCESS PATH, AND STRUCTURALLY RATHER THAN BY REMEMBERING: every arm above that has no binary
     RETURNS, so this line cannot be reached without `cc.status === 0`, and the wasm site's own reason applies
     unchanged — stamping after a failed link marks whatever binary a PREVIOUS build left as belonging to this
     revision, which is a number about nothing with the stamp itself doing the lying.
     The cone is `STAMP_CONE`, which is what this link compiled: engine/lexbor/source is part of `sources`,
     so a dirty file there is a file this program contains.
     THIS PARAGRAPH SAID THE CONE WAS `wider than the wasm stamp's by engine/lexbor` AND THAT THE WASM'S OMISSION
     WAS `not a reason to narrow this one`. It was true when written and the difference is GONE — the wasm cone
     was widened to match and both now read one constant. The sentence is kept because its ARGUMENT is what a
     reader re-derives: the two literals really did differ, and the reason this one was right is the reason the
     other one was wrong.
     AND A DIRTY CONE IS RECORDED HERE RATHER THAN REFUSED, which is the opposite call from the wasm install
     gate and is FORCED rather than chosen: clang has already written `bin` by the time this line runs, so there
     is no previous artifact left for a refusal to preserve, and refusing would leave exactly the unstamped
     binary this call exists to end — an absent record where a dirty one is the honest statement. A refusal
     becomes meaningful here the day this link writes its output to a staging path and renames it on success,
     and not before. */
  const rev = stampArtifact(bin, STAMP_CONE, NATIVE_REGIME, intlEnvironment(nativeIntlHost(bin)));
  /* THE REGIME IS IN THE LINE THAT NAMES THE BINARY, for the reason the wasm install line gives about itself: a
     green line from a program with its invariants compiled out is a SMALLER claim than one from a program with
     them armed, and two claims of different size may not share a spelling. */
  console.log("[build] OK -> " + bin + " (head " + rev.head + ", " + (coneReading(rev) || "clean cone") + ", "
              + NATIVE_REGIME + " asserts; both entries: the fixture, and `--abi` over the shipped qjs_* ABI)");
  if (instrument === "reach") {
    const t = await writeReachTable(bin);
    console.log("[build] reach table -> " + t.path + " (" + t.guards + " flags over " + t.functions +
                " functions, build ID " + t.buildId + ")");
    if (REACH_STORE === null)
      console.log("[build] reach rows: none — APICLIENT_REACH_STORE named no store at build time, so this program " +
                  "records nothing");
    else {
      const at = installReachTable(t.path, bin, t.buildId, REACH_STORE), p = pruneReachStore(REACH_STORE);
      console.log("[build] reach store " + REACH_STORE + ": table -> " + at + "; each --doc run writes rows/<doc>@" +
                  t.buildId + ".reach. Pruned " + p.rows + " superseded row(s) and " + p.tables + " table(s) of " +
                  "programs that are gone; " + p.documents + " document(s) hold a row, over " + p.kept + " table(s)");
    }
  }
  return { bin, stage: { label: "native link (" + target + ")", verdict: "PASS", code: 0, kind: null } };
}

/* The environment pins an artifact answers ECMAScript's implementation-defined questions with, read from the one
   header that states them (core/intl/intl_environment.h), beside the Intl host whose data answers the rest. */
/* The audit program (`node engine/build.mjs native audit`): the audit-regime bitcode of every source linked into
   one module and run through AUDIT_PASSES, and beside it, through the same passes, the gate's control unit.
   engine/dcheckgate.mjs reads both; nothing links or runs them. The stamp names the revision compiled. */
const AUDIT_CONTROL = join(ENGINE, "tests", "dcheckgate_control.c");
function auditProgram(objs, controlObj, target, bin) {
  const label = "native audit link (" + target + ")";
  const failed = (why) => ({ bin: null, stage: { label, verdict: "FAILED — " + why, code: 1, kind: STAGE_KIND.DEFECT } });
  rmSync(bin, { force: true });
  rmSync(bin + ".stamp.json", { force: true });
  rmSync(bin + ".control", { force: true });
  const linked = bin + ".linked";
  const ln = spawnSync("llvm-link", [...objs, "-o", linked], { stdio: "inherit" });
  if (ln.status !== 0) return failed("llvm-link " + (ln.error ? ln.error.code : "rc=" + ln.status));
  const op = spawnSync("opt", ["-passes=" + AUDIT_PASSES, linked, "-o", bin],
                       { stdio: "inherit" });
  rmSync(linked, { force: true });
  if (op.status !== 0) return failed("opt " + (op.error ? op.error.code : "rc=" + op.status));
  const oc = spawnSync("opt", ["-passes=" + AUDIT_PASSES, controlObj, "-o", bin + ".control"], { stdio: "inherit" });
  if (oc.status !== 0) return failed("opt over the control " + (oc.error ? oc.error.code : "rc=" + oc.status));
  const rev = gateRevision(STAMP_CONE);
  writeFileSync(bin + ".stamp.json", JSON.stringify({ head: rev.head, dirty: rev.dirty, cone: STAMP_CONE,
                                                       regime: "audit", objects: objs.length }, null, 1));
  console.log("[build] OK -> " + bin + " (head " + rev.head + ", " + (coneReading(rev) || "clean cone") +
              ", " + objs.length + " objects; read by node engine/dcheckgate.mjs)");
  return { bin, stage: { label, verdict: "PASS", code: 0, kind: null } };
}

function intlEnvironment(intlHost) {
  const header = readFileSync(join(HOST, "browser", "core", "intl", "intl_environment.h"), "utf8");
  const zone = /^#define INTL_SYSTEM_TIME_ZONE "([^"]+)"$/m.exec(header);
  const locale = /^#define INTL_DEFAULT_LOCALE "([^"]+)"$/m.exec(header);
  if (!zone || !locale)
    throw new Error("[build] core/intl/intl_environment.h states no INTL_SYSTEM_TIME_ZONE or INTL_DEFAULT_LOCALE");
  return { defaultLocale: locale[1], systemTimeZone: zone[1], intlHost };
}
/* The wasm artifact's Intl host data, as the smoke program states it: it links the production ABI's objects and
   the same ICU archives. */
function wasmIntlHost() {
  if (SMOKE_LINK.code !== 0) throw new Error("[build] the smoke program did not link, so no wasm program states its Intl host");
  const r = spawnSync(wasmNode(), [...ABI_NODE_FLAGS, join(OUT, "qjs.js"), "--intl-host"], { encoding: "utf8" });
  if (r.status !== 0) throw new Error("[build] qjs.js --intl-host " + spawnFailure(r) + ": " + r.stderr);
  return JSON.parse(r.stdout).ok;
}
/* The native artifact's Intl host data, as the artifact itself states it. */
function nativeIntlHost(bin) {
  const r = spawnSync(bin, ["--intl-host"], { encoding: "utf8" });
  if (r.status !== 0) throw new Error("[build] " + bin + " --intl-host " + spawnFailure(r) + ": " + r.stderr);
  return JSON.parse(r.stdout).ok;
}

const NATIVE = process.argv.includes("native");
/* `native-host` is a wasm build (the ABI artifact) followed by the native host's own build and run. */
const NATIVE_HOST_MODE = process.argv.includes("native-host");
const REACH = process.argv.includes("reach");
if (REACH && !NATIVE)
  throw new Error("[build] `reach` names the native reach program; ask for it as `node engine/build.mjs native reach`.");
if (NATIVE) {
  /* The sanitizer, if any: the first kind SAN_KIND declares that the command line names. */
  const kind = Object.keys(SAN_KIND).find((k) => process.argv.includes(k)) || "none";
  /* The assertion regime: `dev` unless `release` or `audit` is asked. The emcc CFLAGS read the same word, and
     this branch reports and exits before the wasm link. */
  const dev = process.argv.includes("release") ? "release" : process.argv.includes("audit") ? "audit" : "dev";
  const built = await nativeProgram(kind, dev, REACH ? "reach" : "none");
  report([onHost(built.stage, STAGE_HOST.NATIVE)], [], ACT.COMPILE, REVISION, null);
}

const ICU_WASM_TARGET = icuWasm64(EMSDK, [...WASM_TARGET, ...WASM_SJLJ]);
const ICU_WASM = await icuTree(ICU_WASM_TARGET);
const WUFFS_WASM = wuffsTree(ICU_WASM_TARGET);
const WEBP_WASM = webpTree(ICU_WASM_TARGET);
const HARFBUZZ_WASM = await harfbuzzTree(ICU_WASM_TARGET, ICU_WASM);
const JPEG_WASM = jpegTree(ICU_WASM_TARGET);
const PNG_WASM = pngTree(ICU_WASM_TARGET);
const SKCMS_WASM = skcmsTree(ICU_WASM_TARGET);

/* The exports the host calls — and the previous sentence here ("emscripten drops anything not named") is
   DELETED, because it is not the mechanism and stating a wrong one is how a check gets skipped as redundant.
   `QJS_EXPORT` is `EMSCRIPTEN_KEEPALIVE`, which is `__attribute__((used))`, and EXPORT_KEEPALIVE defaults to 1
   outside MINIMAL_RUNTIME — so an entry left off this list may well reach `Module` anyway, by the accident of a
   default that another setting flips. AN ABI REACHED BY ACCIDENT IS NOT AN ABI: what this list decides is
   `--export=` on wasm-ld and `Module._x` on purpose, and the entry that is only there when the toolchain feels
   like it is the entry that vanishes in the build nobody re-checked. So the list is ENFORCED rather than
   asserted about — `qjs_perform` and `qjs_host_answer_remote` (the peer's half of the cross-instance seam, the
   only entries by which one instance is ASKED to perform another's operation) were written, linked and left
   off it, and no gate said a word. */
const QJS_ABI = ["qjs_init", "qjs_load", "qjs_join", "qjs_check_request_policy", "qjs_referrer_policy",
                 "qjs_bundle_id", "qjs_set_binary_digest", "qjs_begin",
                 "qjs_step",
                 "qjs_result", "qjs_surface", "qjs_result_next", "qjs_park_next", "qjs_park_blob",
                 "qjs_park_blob_bytes", "qjs_park_blob_put", "qjs_teardown",
                 "qjs_pending", "qjs_pending_awaits", "qjs_request", "qjs_provide", "qjs_provide_body", "qjs_decline", "qjs_level1_account", "qjs_set_host_turn", "qjs_set_spill_store", "qjs_set_platform_room",
                 "qjs_request_park", "qjs_park_room", "qjs_emit_partial", "qjs_novelty_learn", "qjs_novelty_take", "qjs_record_take", "qjs_request_dump", "qjs_dumps",
                 "qjs_host_requests", "qjs_host_answer", "qjs_host_reply", "qjs_host_decline", "qjs_host_notices", "qjs_route",
                 "qjs_set_referenced", "qjs_set_arrival", "qjs_set_attacker_site", "qjs_refire", "qjs_adopt_environment", "qjs_receive_cookies", "qjs_referenced", "qjs_perform", "qjs_host_answer_remote", "qjs_host_answers_exhausted", "qjs_world_gone",
                 "qjs_paint", "qjs_paint_bytes", "qjs_paint_document", "qjs_paint_layers", "qjs_paint_picture",
                 "qjs_paint_width", "qjs_paint_height",
                 "qjs_paint_offers", "qjs_paint_marks", "qjs_paint_complete",
                 "qjs_paint_offer_outcome", "qjs_paint_decline", "qjs_paint_elements",
                 "qjs_paint_world", "qjs_paint_forced", "qjs_paint_framed", "qjs_paint_title", "qjs_paint_title_bytes", "qjs_paint_loaded", "qjs_paint_canvas_color", "qjs_paint_serial", "qjs_paint_ahead", "qjs_paint_ahead_bytes",
                 "qjs_request_paint_every_world", "qjs_set_observed_world", "qjs_set_presented", "qjs_pace_clock", "qjs_paced_wait", "qjs_paced_reached", "qjs_set_popups_allowed",
                 "qjs_person_pointer", "qjs_person_move_waiting", "qjs_person_wheel", "qjs_person_traverse", "qjs_person_fragment", "qjs_person_command", "qjs_watch_proof", "qjs_set_seen", "qjs_set_readers", "qjs_seat_history_entry", "qjs_person_resize", "qjs_person_key", "qjs_person_leave", "qjs_apply_view_state",
                 "qjs_person_hit_intent", "qjs_set_replays_person", "qjs_person_act", "qjs_person_ended",
                 "qjs_person_navigate", "qjs_person_quit", "qjs_person_display"];

/* THE LIST IS THE ABI, SO THE ENTRY POINT AND THE LIST ARE ONE FACT AND ARE CHECKED AGAINST EACH OTHER. Both
   directions are a real defect and neither has a symptom at build time: an entry main.c defines and this omits
   is a capability the native host cannot call; a name here that main.c does not
   define is `--export=` of a symbol that does not exist, which wasm-ld reports as an undefined export only
   because ERROR_ON_UNDEFINED_SYMBOLS happens to be on. Read from the source rather than restated: `QJS_EXPORT`
   is exactly the marker main.c puts on every ABI body.
   IT IS A HELPER WITH ONE CALLER, WHICH IT HAS BEEN TWICE BEFORE AND IN OPPOSITE DIRECTIONS. It was inlined
   once on the argument that "a helper kept for a caller that no longer exists is scaffolding", then made a
   helper again when a second program with its own entry arrived, and that program is deleted. It stays a
   helper because the argument for inlining it was wrong even when it was true: a second copy of these lines is
   the hand-maintained list this file spends its length warning about, and the shape it fails in is silence —
   an entry added to one program's list with the copy for the other left unedited exports nothing and says
   nothing. A function whose parameters are exactly the four facts that differ per program costs nothing to
   keep and is what makes the next program's check one line rather than a transcription. */
function abiCheck(program, entrySrc, marker, prefix, list) {
  const src = readFileSync(entrySrc, "utf8");
  const re = new RegExp(marker + "\\s+[\\w \\t*]+?\\b(" + prefix + "\\w+)\\s*\\(", "g");
  const defined = [...new Set([...src.matchAll(re)].map((m) => m[1]))];
  const missing = defined.filter((f) => !list.includes(f));
  const phantom = list.filter((f) => !defined.includes(f));
  if (missing.length || phantom.length) {
    console.error("[build] the " + program + " ABI list and its entry's " + marker + " bodies disagree — the\n" +
                  "[build] list IS the ABI, so a disagreement is either an entry nothing can call or an export\n" +
                  "[build] of nothing (" + entrySrc + "):\n" +
                  (missing.length ? "[build]   defined in the entry, missing from the list: " + missing.join(", ") + "\n" : "") +
                  (phantom.length ? "[build]   named in the list, defined nowhere:          " + phantom.join(", ") + "\n" : ""));
    /* A DEFECT AND NOT A CENSUS: this is TWO OF THIS TREE'S OWN FILES DISAGREEING about one fact, so it names
       what to fix and a change is what causes it. It is a count of nothing — the list either IS the ABI or is
       not. */
    return { label: program + " ABI list", verdict: "FAILED (list vs " + marker + " bodies)", code: 1,
             kind: STAGE_KIND.DEFECT };
  }
  return { label: program + " ABI list", verdict: "PASS", code: 0, kind: null };
}
/* IT FAILS THE RUN AND IT IS NOT A DOOR EITHER. This check is about ONE program's export list, and it used to
   exit before anything was compiled — so a name added to main.c and not to QJS_ABI took the SMOKE gate, which
   has no export list and does not know main.c exists, out of the run with it. It reports its own verdict; what
   it withholds is the one thing it is actually about, the ABI link (an `--export=` of a name defined nowhere is
   what wasm-ld would report, less clearly and only by the accident of ERROR_ON_UNDEFINED_SYMBOLS). */
const ABI_LIST = abiCheck("renderer", join(HOST, "main.c"), "QJS_EXPORT", "qjs_", QJS_ABI);

/* COMPILE FLAGS AND LINK FLAGS ARE SEPARATED, and that separation is what lets both entries be verified.
   They used to be one list handed to one emcc invocation that compiled and linked together, which forced two
   things: every build recompiled all 130-odd sources from scratch, and only ONE entry could be produced per
   run. The consequence was that the shipped ABI entry — the one the native host actually loads — was never
   LINKED by any default gate. It was compiled to a throwaway object, which catches a missing #include and a
   bad declaration and catches NOTHING about an undefined symbol; a qjs_* body calling a function deleted from
   the tree passed that check and would have failed only in the shipped host. §Testing's rule is that the shipped
   entry is the one that rots, and half a check is how it rots quietly.
   The two programs differ ONLY in which ENTRY OBJECTS enter the link, so compiling once into shared objects
   and linking twice costs one extra link and closes that hole completely.
   ONE OF THEM TAKES BOTH, AND THAT IS NOT A BLURRING OF THE TWO. `main.c` has no `main()`, so it is an entry
   only in the sense of owning the `qjs_*` bodies — and `test_forced.c` is now a HOST of those bodies (its
   `--abi` arm drives a document through them), so the smoke program needs them the way it needs any other
   component. The ABI program does NOT take the smoke object in return: `test_forced.c` owns `main()` and the
   whole fixture graph behind it, and neither belongs in the artifact the native host loads. */
/* THE WARNING LIST, ONE COPY. Two existed, and the comment above the second said it was "taken from the same
   place rather than restated" while restating it — a second copy of a build's configuration, which is the same
   defect as a second copy of its source list. Turning one diagnostic back on had to be done twice or the
   sanitized program stops being the program.
   `-Wformat-truncation` IS NOT IN IT, DELIBERATELY. It was, and it hid a real defect: a lane's new DFAIL wrote
   526 bytes into 320, which is silent truncation of the one mechanism this project uses to say what to build —
   a crash that names less than it knows. The diagnostic caught it and this build had switched it off. Keeping
   that suppression out is the decision, and the DEFECT SHAPE is what makes it permanent: a `-Wno-` on a
   diagnostic about a BOUNDED WRITE is a decision to stop being told that a crash message was cut, and a cut
   crash message is this project's forcing function arriving short.
   THE PRICE THAT USED TO BE QUOTED HERE WAS `ONE warning across 40 host translation units, plus three in url.c
   that are all u->port into a 7-byte buffer`, AND IT IS REWRITTEN RATHER THAN DELETED BECAUSE A READER WHO
   MEETS A NOISY DIAGNOSTIC RE-DERIVES THE URGE TO SUPPRESS IT AND WILL WANT TO KNOW WHAT IT COST LAST TIME.
   Both halves had gone stale, in the direction that argues for suppressing: `40` was the host cone when the
   figure was taken and `sources.filter(p => p.startsWith("engine/host/")).length` answers 456 today, so a
   reader pricing the flag was reading a denominator an order of magnitude low — and the FOUR warnings it
   quotes are GONE, url.c's three included, so the price a reader weighs against the flag is now nothing at
   all. A stale cost is the one coordinate that makes a live protection look expensive.
   SO THE DERIVATION IS THE ARTIFACT AND NOT THE FIGURE, and it is one loop a reader can run over this very
   list: compile each of `sources` with exactly this CFLAGS array and `-fsyntax-only`, and count
   `[-Wformat-truncation]`. MEASURED THAT WAY AT 24ff01a: ZERO, over all 456.
   AND THE ONE THING NO FIGURE HERE EVER SAID, WHICH IS THE HALF A READER ACTUALLY NEEDS: `at the level -Wall
   gives` reads as a price measured at a level THIS BUILD DOES NOT USE, since `-Wall` is nowhere in CFLAGS —
   so the sentence quietly invited the reading that the diagnostic is off here. It is NOT. Established with an
   armed control rather than inferred: a deliberately truncating `snprintf` into an 8-byte buffer is reported
   `[-Wformat-truncation]` by this exact flag array with NO `-Wall`, identically with `-Wall` added, and
   identically with the flag named explicitly — clang enables it by default, so the protection above is live in
   the shipped build. The same control settles the neighbouring question for free: adding `-Wall` to this array
   produces ZERO diagnostics across all 456, so `-Wall` is free AND buys nothing visible, which is why it is
   not here either. The rest of the list stays quiet for the reason below. */
const CFLAGS = [
  ...dashI(ENGINE_INCLUDE_ROOTS),   // declared once beside the source sets; see ENGINE_INCLUDE_ROOTS
  /* -Werror ON IMPLICIT DECLARATIONS, and the reason `-w` is NOT here beside it. A missing #include makes C
     assume `int (...)`, so a returned 64-bit POINTER comes back TRUNCATED — a segfault with no diagnostic, and
     it happened: window.c called window_proxy_name without its header and the whole corpus segfaulted inside
     strcmp. This line used to read `-w -Werror=implicit-function-declaration`, which does NOT work: `-w`
     suppresses the diagnostic outright, so the -Werror= promotion has nothing left to promote. The quiet list
     is explicit for that reason, and the moment it went in the gate found three more missing includes. */
  "-O1", ...QUIET_WARNINGS, ...WASM_TARGET, ...WASM_SJLJ,
  "-isystem", join(icuHome(ICU_WASM_TARGET.name), "include"),
  "-isystem", join(wuffsHome(ICU_WASM_TARGET.name), "include"),
  "-isystem", join(webpHome(ICU_WASM_TARGET.name), "include"),
  "-isystem", join(harfbuzzHome(ICU_WASM_TARGET.name), "include"),
  "-isystem", join(jpegHome(ICU_WASM_TARGET.name), "include"),
  "-isystem", join(pngHome(ICU_WASM_TARGET.name), "include"),
  "-isystem", join(zlibHome(ICU_WASM_TARGET.name), "include"),
  "-isystem", join(skcmsHome(ICU_WASM_TARGET.name), "include"),
  "-D_GNU_SOURCE", "-DENABLE_DUMPS",
  /* `__FILE__` IS REPO-RELATIVE, AND THAT IS A CORRECTNESS FLAG AND NOT A TIDINESS ONE. Every source reaches
     the compiler by absolute path, so without this the string that bakes into an object — the one a DCHECK
     prints as `@WHY <cond> at <file>:<line>` — is the absolute path of the directory the build happened to run
     in. §Testing runs gates from a frozen snapshot that is deleted afterwards, so the file every abort named
     was a path that no longer exists, in a tree no revision contains; `engine/host/browser/core/dom/x.c:123` is
     an answer the reader can open. It is also what makes an object PATH-INDEPENDENT — measured: two checkouts
     of one revision emit BYTE-IDENTICAL objects with this flag and differ without it — which is the property
     the content-addressed object names below rely on to be shareable rather than merely equal-looking.
     It rewrites `__FILE__` and debug paths only; the -MMD dependency list keeps real absolute paths, which is
     what the identity code below re-roots for itself. */
  "-ffile-prefix-map=" + ROOT + "/=",
  // Offensive-programming build mode (check.h): DEV (default) keeps every DCHECK live so a should-never-happen
  // aborts LOUD at its origin; a `release` arg compiles them out (the release exemption — the user is not
  // crashed on an unsupportable state). CHECK (OOM/security) stays fatal in both.
  "-DAPICLIENT_DEV=" + (process.argv.includes("release") ? "0" : "1"),
];

/* WHICH ASSERTION REGIME AN ARTIFACT WAS COMPILED IN, READ BACK OUT OF THE LIST ITS COMPILER WAS HANDED.
   THE STAMP STATES THIS AND IT IS THE AXIS THAT DECIDES WHAT AN ABSENT ABORT MEANS. `-DAPICLIENT_DEV=0`
   compiles every DCHECK and DFAIL out (check.h), so a release artifact's silence is TOTAL: "no abort fired"
   is the CONFIRMING reading for every assert-based prediction ever made against it, at any depth, and
   CLAUDE.md's cure for an absent crash — pair the absence with a reachability witness — does not reach it,
   because the path WAS taken and the check was simply not in the program. A reader holding a stamp's `head`,
   `branch`, empty `dirty` and `at` has four true facts and still cannot say whether the artifact they name
   could have failed.
   IT IS READ BACK OUT OF `cflags` RATHER THAN RE-DERIVED FROM argv, which is the whole of why it can be
   trusted. A second `process.argv.includes("release")` beside the stamp would be a second copy of "am I in
   release mode", and a stamp that disagrees with the flags is worse than a stamp that says nothing: it is a
   scored-looking answer to the one question that decides whether an absence is evidence. This is the move
   `depRecord` makes below — the object identity is derived from the same CFLAGS array the link uses rather
   than restated — applied to the record a driver reads.
   AND IT IS PER ARTIFACT, NEVER PER RUN, WHICH THIS BUILD ALREADY PROVES: `node engine/build.mjs release`
   links a DEV=0 wasm and compiles its native verdict host at DEV=1 in the SAME invocation, and the comment at
   that `nativeProgram("none", "dev", "none")` call says so in as many words. A per-run answer would therefore be
   false of one of the two programs it described. The native target already carries its own regime in its
   BINARY NAME and its STAGE LABEL for the reason stated above `nativeProgram`; the wasm artifact carried it
   nowhere, and this is that same fact in the one record the wasm has.
   IT THROWS, AND IT THROWS HERE RATHER THAN AT THE STAMP. The stamp is written after the link, so a build that
   cannot say what it compiled would otherwise put an eight-minute compile between the defect and the
   diagnosis. Zero matches and two matches are refusals for one reason: a list with no `-DAPICLIENT_DEV` gets
   check.h's own `#ifndef` default and this function would be GUESSING which, and a list with two has a
   last-one-wins answer no reader of the record can see. */
function regimeOf(cflags, what) {
  const hits = cflags.filter((f) => f.startsWith("-DAPICLIENT_DEV="));
  const word = hits.length === 1
    ? { "-DAPICLIENT_DEV=0": "release", "-DAPICLIENT_DEV=1": "dev" }[hits[0]]
    : undefined;
  if (word === undefined)
    throw new Error("[build] cannot state the assertion regime " + what + " is compiled in: its flag list "
                  + "carries " + hits.length + " `-DAPICLIENT_DEV=` flag(s)"
                  + (hits.length ? " (" + hits.join(" ") + ")" : "") + " and this build names only check.h's "
                  + "own two values. The build stamp records that regime and a driver reads it to decide "
                  + "whether an ABSENT ABORT from this artifact is evidence of anything, so a build that "
                  + "cannot name it may not write one.");
  return word;
}
/* TAKEN AT DEFINITION, so the refusal above lands before the first compiler runs rather than after the link. */
const WASM_REGIME = regimeOf(CFLAGS, "the wasm artifact");

const LDFLAGS_COMMON = [
  ...HARFBUZZ_WASM.libs,      // the pinned HarfBuzz, which the text shaper answers from, before the ICU it reads,
  ...ICU_WASM.libs,           // and the pinned ICU4C with its data, which the Intl host answers from,
  ...WUFFS_WASM.libs,         // the pinned Wuffs, libwebp, libjpeg-turbo, libpng with its zlib and skcms,
  ...WEBP_WASM.libs,          // which the image decoder answers from,
  ...JPEG_WASM.libs,
  ...PNG_WASM.libs,
  ...SKCMS_WASM.libs,
  "-lc++", "-lc++abi",        // with the C++ runtime it is compiled against (emcc links it only as em++)
  // Opt-in `assert` build: emscripten ASSERTIONS=2 turns a bare terse `Aborted()` into an INFORMATIVE crash
  // (the failing C assert + file:line — e.g. a refcount/gc_obj_list leak), the offensive-programming ideal of a
  // LOUD *and* diagnosable dev failure. Off by default so normal dev builds stay fast; enable when debugging.
  ...(process.argv.includes("assert") ? ["-sASSERTIONS=2"] : []),
  /* The architecture's ceiling, not a budget: emscripten stops the heap at 2 GiB unless told otherwise, so
     the growth flag alone is a cap. The forced multi-path frontier holds every flow's COW delta in RAM until
     the cold tier pages its tail out, so the ceiling is the address space WASM_ADDRESS_BYTES states. The
     sanitized target is not here: see `sanitize` above. */
  ...WASM_TARGET, ...WASM_SJLJ, "-sALLOW_MEMORY_GROWTH=1", "-sMAXIMUM_MEMORY=" + WASM_ADDRESS_BYTES,
  /* A growth asks the platform for what sbrk asked, rounded up to the 64 KiB page. emscripten_resize_heap's
     default overgrows to min(heap * 1.2, request + MEMORY_GROWTH_GEOMETRIC_CAP's 96 MiB) and its cut-down retries
     keep the cap, so below 96 MiB of platform room every growth is refused however small the request, while the
     engine's limit is that room (solver/ram_limit.h's platform-room source). */
  "-sMEMORY_GROWTH_GEOMETRIC_STEP=0",
  "-sSTACK_SIZE=8388608",
  /* INITIAL_HEAP, stated, so the initial memory is static data + stack + this heap and tracks the binary. Left
     unstated, emscripten (tools/link.py set_initial_memory) drops INITIAL_HEAP whenever MAXIMUM_MEMORY is given
     and falls back to a fixed 16 MiB INITIAL_MEMORY, which the dev smoke binary's fixtures outgrew. A starting
     size, never a cap: ALLOW_MEMORY_GROWTH and MAXIMUM_MEMORY decide the ceiling. */
  "-sINITIAL_HEAP=16777216",
  /* THE MODULE NAMES ITS OWN FUNCTIONS, so a stack is readable without a second instrument. `wasm-ld` strips
     the name section by default — emscripten's own `building.py` says so in its own words, "wasm-ld can strip
     debug info for us. this strips both the Names section and DWARF, so we can only use it when we don't need
     any of those things" — and this build set nothing that turns that off, so every shipped `qjs.wasm` carried
     exactly ONE custom section (`target_features`, 148 bytes) and every abort printed `wasm-function[7391]`.
     THAT IS WHAT MADE FIVE CONSECUTIVE LAYOUT ABORTS COST A LANE EACH: with no subject in the frame list, the
     asking function was all anyone had, and four of the five next-abort predictions made from it named the
     wrong box. An index is an ordinal into a link, so it is also the §AN-INDEX-NAMES-A-THING-ONLY-WHILE-THE-
     SET-IS-FIXED defect wearing a stack trace: the same number means a different function in the next build,
     and it means a different function in the ABI binary than in the smoke binary of the SAME build (measured:
     all 17 frames of one stack land inside their bodies in one and outside them in the other).
     `--profiling-funcs` sets EMIT_NAME_SECTION and NOTHING else — it does not raise the debug level, so no
     codegen changes and the emitted code is the same program. It costs SIZE only, and the size is MEASURED
     rather than estimated, because a cost carried as a range is a cost nobody can weigh: two links of ONE
     revision, every other input shared, gave 14991347 bytes without and 15252790 with — +261443, or +1.74%,
     of which the `name` section is 254334. Re-measure it the same way if it ever needs re-arguing; do not
     quote this number against a later tree, which is what §Testing means about a result belonging to the
     revision it was taken at. This is the one flag that RETIRES an instrument rather than adding one, which
     is why it belongs on the default link and not behind an opt-in arg: a symbolizer reached by REMEMBERING
     to pass a flag is a symbolizer nobody has at the moment the crash lands. */
  "--profiling-funcs",
];
// The smoke entry RUNS on load and exits with the @H/@S pass code; the ABI entry is driven by its host
// through ccall, so its runtime must stay alive across qjs_step re-entries and be importable as an ES module.
/* Its main is a promising export (JSPI's default list), so the fixture's disk tier can suspend it (solver/spill_js.h);
   the pre-js states that tier, the trusted zone's own store (engine/smoke_pre.js). */
const LDFLAGS_SMOKE = ["-sEXIT_RUNTIME=1", "-sJSPI=1", "--pre-js", join(ENGINE, "smoke_pre.js")];
/* The promising exports (JS Promise Integration): a step can wait on the host inside itself, and each can wait on the
   disk tier (solver/spill_js.h), so every driver awaits them (`ccall(..., { async: true })`) and every node that loads
   this module runs with ABI_NODE_FLAGS, since emsdk's node needs the flag. The native host answers those imports in
   place (host/engine/src/imports.rs). */
const ABI_PROMISING = ["qjs_step", "qjs_park_next", "qjs_park_blob", "qjs_teardown"];
const LDFLAGS_ABI = [
  "-sEXPORTED_FUNCTIONS=" + JSON.stringify(QJS_ABI.map((f) => "_" + f).concat(["_malloc", "_free"])),
  /* HEAPU8 IS AN EXPORT, and it is the one every byte that crosses this ABI travels through. Fetch §2.2.5's
     body is a BYTE SEQUENCE, so the zone places it with `M.HEAPU8.set(bytes, p)` and hands `qjs_provide`
     a (ptr, len) — text cannot carry one and every way of making it able to is an encode by a zone with
     no business performing one. Emscripten does not export the heap views by default and answers a read
     of an unexported one by ABORTING the module, so omitting it here is not a missing convenience, it is
     the whole byte path failing at its first use. */
  "-sEXPORTED_RUNTIME_METHODS=" + JSON.stringify(["ccall", "lengthBytesUTF8", "stringToUTF8", "HEAPU8"]),
  "-sMODULARIZE=1", "-sEXPORT_ES6=1", "-sEXPORT_NAME=createQJS", "-sINVOKE_RUN=0",
  "-sSIGNATURE_CONVERSIONS=" + abiSignatureConversions(),
  "-sJSPI=1", "-sJSPI_EXPORTS=" + JSON.stringify(ABI_PROMISING),
];
/* The node flags every spawn that loads the ABI module passes (LDFLAGS_ABI's JSPI). */
const ABI_NODE_FLAGS = JSPI_NODE_FLAGS;
/* Each `QJS_EXPORT` prototype in engine/host/qjs_abi.h as an emscripten conversion signature: the return,
   then each parameter, `p` for a pointer and `_` (no conversion) for an `int`, an `unsigned`, a `double`, a
   `uint64_t` or `void`: an i32, an f64 or an i64 crosses as itself on wasm64, and a JS caller holds the last as a
   BigInt. Any other scalar type throws, since its width is the target's and this reading would have to guess it. */
function abiPointerSignatures() {
  const src = readFileSync(join(HOST, "qjs_abi.h"), "utf8");
  const kind = (decl, where) => {
    if (decl.includes("*")) return "p";
    const type = decl.trim().split(/\s+/).filter((w) => !/^qjs_\w+$/.test(w));
    const scalar = type.length > 1 ? type.slice(0, -1).join(" ") : type.join(" ");
    if (["void", "int", "unsigned", "unsigned int", "double", "uint64_t"].includes(scalar)) return "_";
    throw new Error(`[build] ${where} in engine/host/qjs_abi.h is \`${decl.trim()}\`, neither a pointer nor ` +
                    `a scalar of a fixed width; state its wasm64 conversion here before it crosses the ABI`);
  };
  const sigs = new Map();
  for (const m of src.matchAll(/^QJS_EXPORT\s+([^;(]*?)\b(qjs_\w+)\s*\(([^)]*)\)\s*;/gm)) {
    const params = m[3].trim() === "void" ? [] : m[3].split(",");
    sigs.set(m[2], kind(m[1] + " " + m[2], `${m[2]}'s return`) +
                   params.map((d, i) => kind(d, `${m[2]}'s parameter ${i}`)).join(""));
  }
  return sigs;
}
/* Every ABI entry that takes or returns a pointer, as `name:sig` for emscripten's SIGNATURE_CONVERSIONS: under
   Memory64 a pointer is an i64, which JS holds as a BigInt, and the wrapper emscripten generates from this
   converts a number in and out, so every caller of the ABI passes and receives plain numbers on both
   targets. A promising export answers a Promise, which that wrapper would read as NaN, so its pointer is left to the
   awaiting driver to convert. `_malloc` and `_free` are emscripten's own and already wrapped. */
function abiSignatureConversions() {
  const sigs = abiPointerSignatures();
  for (const f of ABI_PROMISING) sigs.set(f, "_" + sigs.get(f).slice(1));
  return QJS_ABI.filter((f) => {
    if (!sigs.has(f))
      throw new Error(`[build] ${f} is on the ABI list and engine/host/qjs_abi.h declares no \`QJS_EXPORT\` ` +
                      `prototype for it, so its pointer parameters cannot be stated to the wasm64 link`);
    return sigs.get(f).includes("p");
  }).map((f) => `${f}:${sigs.get(f)}`).join(",");
}

/* THE EMCC TOOLCHAIN IS BUILT HERE AND NOT WITH `toolchain()` ABOVE, AND THE REASON IS A REQUIREMENT RATHER
   THAN A TASTE: this is the only line in the file that calls `requireEmcc()` at module scope, so it is what
   decides whether a target that never spawns emscripten can run on a box without it. The `native` target ends
   in a `report()` that always exits, so with this line HERE that target reaches emsdk nowhere — which is the
   property a previous diff deliberately built, and the one the cache's own placement paragraph above refuses
   to pay for. It also reads `CFLAGS`, which is declared below that paragraph.
   SO THERE ARE TWO CALLERS NOW AND THE SECOND IS `nativeProgram`. The sentence that stood here said a second
   caller was not written because "a program that is compiled and not run is §Testing's excluded test one
   layer down"; that condition is met — the native objects arrive in the same diff as the link that consumes
   them and the stages that run it. What has NOT changed is that both compiles name their objects in ONE
   OBJDIR under different ids, which is the property the banner above credits with making a mix-up impossible
   rather than merely detected. */
const WASM_TC = toolchain("emcc", requireEmcc(), ["-v"], /^emcc \(/m, CFLAGS, QJS, true);
/* AND THIS CALLER EXITS, WHICH IS WHAT `compileAll` USED TO DO FOR IT. Unchanged in effect and in exit code:
   there is nothing below this line that a stage table could still report on, because every link, every drive
   and every census is downstream of these objects. The native caller's answer is the other one and the
   paragraph at `compileAll`'s return says why they differ. */
const WASM_COMPILE = await compileAll(WASM_TC, TO_COMPILE);
if (WASM_COMPILE.failed) process.exit(1);
const OBJ_OF = WASM_COMPILE.objs;

/* THE LINK ASKS FOR AN OBJECT BY SOURCE AND IS ANSWERED OR THE BUILD STOPS. Every source either had a name at
   the top of this section or was compiled and named by `adopt`, so an absent entry here is not a link that will
   be short one object — it is a source that reached the link with no compiled identity at all, which can only
   mean the compile loop lost it. Say so at the source rather than hand wasm-ld a shorter list. */
/* IT IS ASKED OF A NAMED SET OF OBJECTS AND NOT OF A GLOBAL ONE, which is the same sentence one line up: with
   two toolchains in this file a bare `OBJ_OF.get(src)` answers a question about WHICH compile silently, and
   the wrong answer is an object that exists, links, and was compiled for another target. An absent entry here
   is still a source that reached the link with no compiled identity; what the parameter removes is the case
   where the entry is PRESENT and belongs to somebody else. */
function mustObj(objs, src) {
  const o = objs.get(src);
  if (!o || !existsSync(o)) {
    console.error("[build] no object for " + src + " — it reached the link with no compiled identity");
    process.exit(1);
  }
  return o;
}
const OBJS_SHARED = SHARED_SOURCES.map((s) => mustObj(OBJ_OF, s));

/* ── LINK BOTH PROGRAMS ───────────────────────────────────────────────────────────────────────────────────
   The ABI artifact is staged in out/stage-abi and installed into out/abi, never beside the smoke program:
   emcc derives the .wasm name from the -o basename, so both emitting into out/qjs.* would share one qjs.wasm
   and overwrite each other.
   AND THAT IS ALL A SEPARATE LINK IS — a separate FILE. There is no `extra` object list here selecting which
   components a program may reach, because a link boundary is not a trust boundary: the objects are the same
   objects, and what wasm-ld leaves out is only what the exports do not reach.
   AND NEITHER LINK IS A DOOR IN FRONT OF THE OTHER: a failing smoke link used to take the production ABI link
   — and with it the only two-instance drive in the tree — out of the run entirely. Both are attempted, both
   are reported, and a program that did not link makes its OWN drive a SKIP with that reason. */
/* The native dev link's static-guard script (see nativeProgram). `parts` are the guarded components, each a name
   and the link inputs it is compiled into (an archive's members match as `archive:*`); each gets a data and a bss
   output section bounded by `__cowguard_<name>_{data,bss}_{start,stop}`, and `.cowguard_probe`, the guard's
   positive control, gets one of its own, armed whatever parts are. Every writable, non-TLS input section of a guarded object is one the
   script gathers, one the loader makes read-only (RELRO), or one of static_guard.h's four declared kinds, which
   stay outside; that is read from the objects here, and solver/static_guard.c asserts at arming that no TU
   straddles a boundary. */
function staticGuardScript(target, parts) {
  const GUARD_SECTIONS = [".data", ".data.rel", ".data.rel.local", ".bss"];   /* local: nativeProgram runs above */
  const RELRO_SECTIONS = [".data.rel.ro", ".data.rel.ro.local", ".init_array", ".fini_array"];
  const DECLARED_SECTIONS = ["cowguard_instrument", "cowguard_activation", "cowguard_registry",
                             "cowguard_token"];   /* static_guard.h's four kinds */
  /* The reach program's coverage flags and PC table stay writable: the instrumentation stores a flag at each
     function entry, while a flow steps. */
  const RECORDER_SECTIONS = ["__sancov_bools", "__sancov_pcs"];
  /* A constructor with a priority (the coverage module constructor's is 2) lands in `.init_array.<n>`, which the
     default script places in .init_array. */
  const relro = (name) => RELRO_SECTIONS.includes(name) || /^\.init_array\.\d+$/.test(name);
  const inputs = parts.flatMap((p) => p.inputs);
  const r = spawnSync("readelf", ["-SW", ...inputs], { encoding: "utf8", maxBuffer: 1 << 28 });
  if (r.status !== 0) throw new Error("[build] readelf could not list the guarded objects' sections: " +
                                      (r.error ? r.error.message : r.stderr));
  let file = null;
  for (const line of r.stdout.split("\n")) {
    const f = /^File: (.*)$/.exec(line);
    if (f) { file = f[1]; continue; }
    const m = /^\s*\[\s*\d+\]\s+(\S+)\s+\S+\s+\S+\s+\S+\s+\S+\s+\S+\s+([A-Z]+)\s/.exec(line);
    if (!m || !m[2].includes("W") || m[2].includes("T") || RECORDER_SECTIONS.includes(m[1])) continue;
    if (!GUARD_SECTIONS.includes(m[1]) && !relro(m[1]) && !DECLARED_SECTIONS.includes(m[1]))
      throw new Error("[build] the guarded object " + file + " has the writable section " + m[1] + ", which " +
                      "the static guard's script neither gathers nor leaves to RELRO; name it in GUARD_SECTIONS " +
                      "(or RELRO_SECTIONS, if the loader maps it read-only)");
  }
  const path = join(OUT, "static-guard-" + target + ".ld");
  const spec = (i) => (i.endsWith(".a") ? '"' + i + ':*"' : '"' + i + '"');
  const each = (p, secs) => p.inputs.map((i) => "    " + spec(i) + "(" + secs + ")\n").join("");
  const section = (p, kind, secs, after, probe) =>
    "SECTIONS {\n  .cowguard_" + p.name + "_" + kind + (kind === "bss" ? " (NOLOAD)" : "") +
    " : ALIGN(CONSTANT(MAXPAGESIZE)) {\n    __cowguard_" + p.name + "_" + kind + "_start = .;\n" + probe +
    each(p, secs) + "    . = ALIGN(CONSTANT(MAXPAGESIZE));\n    __cowguard_" + p.name + "_" + kind +
    "_stop = .;\n  }\n} INSERT AFTER " + after + ";\n";
  writeFileSync(path, parts.map((p) =>
    section(p, "data", GUARD_SECTIONS.filter((x) => x !== ".bss").join(" "), ".data", "") +
    section(p, "bss", ".bss COMMON", ".bss", "")).join("") +
    section({ name: "probe", inputs: [] }, "data", "", ".data", "    *(.cowguard_probe)\n"));
  return ["-Wl,-T," + path];
}
/* The locals a wasm binary's function `fname` declares (WebAssembly 3.0 §5.5.13 Code Section), the function found
   by the name section's function names (Extended Name Section, subsection 1), which --profiling-funcs keeps. */
function wasmFunctionLocals(path, fname) {
  const b = readFileSync(path);
  let i = 8;
  const leb = () => { let v = 0, m = 1, x; do { x = b[i++]; v += (x & 0x7f) * m; m *= 128; } while (x & 0x80); return v; };
  const name = () => { const n = leb(); const t = b.toString("utf8", i, i + n); i += n; return t; };
  const heap = (t) => { if (t === 0x63 || t === 0x64) leb(); };
  const limits = () => { const f = b[i++]; leb(); if (f & 1) leb(); };
  let imported = 0, index = null, bodies = null;
  while (i < b.length) {
    const id = b[i++], size = leb(), end = i + size;
    if (id === 2) for (let n = leb(); n > 0; n--) {
      name(); name();
      const kind = b[i++];
      if (kind === 0) { leb(); imported++; }
      else if (kind === 1) { heap(b[i++]); limits(); }
      else if (kind === 2) limits();
      else if (kind === 3) { heap(b[i++]); i++; }
      else if (kind === 4) { i++; leb(); }
      else throw new Error("[build] " + path + " has an import of unknown kind " + kind);
    } else if (id === 10) {
      bodies = [];
      for (let n = leb(); n > 0; n--) { const sz = leb(); bodies.push(i); i += sz; }
    } else if (id === 0 && name() === "name") while (i < end) {
      const sub = b[i++], subSize = leb(), subEnd = i + subSize;
      if (sub === 1) for (let n = leb(); n > 0; n--) { const at = leb(); if (name() === fname) index = at; }
      i = subEnd;
    }
    i = end;
  }
  if (index === null || bodies === null || index < imported)
    throw new Error("[build] " + path + " names no defined function " + fname + "; the link keeps its name section");
  i = bodies[index - imported];
  let locals = 0;
  for (let n = leb(); n > 0; n--) { locals += leb(); heap(b[i++]); }
  return locals;
}
/* JS_CallInternal's declared wasm locals with every jump to one of its labels written JUMP (qjs/quickjs.c), the
   same in both regimes at dff7cbc87. A direct `goto` that closes a cycle with several entries makes LLVM route
   the region through a dispatcher, which keeps every value live into any entry live across it: one
   `goto exception` measured 613, while a direct `goto restart` or `goto do_getprop_tramp` left 460, closing no
   such cycle. The bound is the baseline plus half that one goto's growth. */
const WASM_JCI_LOCALS = 460;
const WASM_JCI_LOCALS_MAX = 536;
/* `entryObjs` is a LIST because one of the two programs takes two of them — see the note above LDFLAGS: the
   smoke program is a host of the `qjs_*` bodies now, and a parameter that could only ever name one would have
   to be worked around at the one call site that needs both.
   The objects go to emcc in a response file beside the output: under the shell emcc.bat needs, the command is one
   `sh -c` argument, which Linux refuses past MAX_ARG_STRLEN (128 KiB) with E2BIG, and the object list alone passes
   that. One path per line, quoted, which emcc's response-file reader (shlex) splits as a shell would. */
function link(what, entryObjs, ldflags, out, hostContract = false) {
  const rsp = out + ".objs.rsp";
  writeFileSync(rsp, [...OBJS_SHARED, ...entryObjs].map((o) => {
    if (/["\n]/.test(o)) throw new Error("[build] an object path holds a quote or a newline: " + o);
    return '"' + o + '"';
  }).join("\n") + "\n");
  const l = spawnSync(requireEmcc(), ["@" + rsp, ...LDFLAGS_COMMON, ...ldflags, "-o", out],
                      { stdio: "inherit", shell: true, cwd: QJS });
  if (l.status !== 0) {
    const why = spawnFailure(l);
    console.error("[build] " + what + " LINK FAILED " + why);
    return { label: what + " link", verdict: "FAILED " + why, code: l.status || 1, kind: STAGE_KIND.DEFECT };
  }
  const trampolines = wasmImports(out.replace(/\.m?js$/, ".wasm")).map((x) => x.name).filter((n) => n.startsWith("invoke_"));
  if (trampolines.length) {
    console.error("[build] " + what + " link imports " + trampolines.join(" ") + ": JS setjmp trampolines, each " +
                  "a Suspending import under JSPI that throws on a stack no promising export holds (WASM_SJLJ)");
    return { label: what + " link", verdict: "DEFECT — imports " + trampolines.length + " invoke_* trampoline(s)",
             code: 1, kind: STAGE_KIND.DEFECT };
  }
  /* The module the native host instantiates imports exactly what host/engine/src/imports.rs defines for the
     module's regime. */
  if (hostContract) {
    const d = importDifferences(out.replace(/\.m?js$/, ".wasm"), WASM_REGIME, ROOT);
    if (d.extra.length + d.missing.length) {
      for (const x of d.extra) console.error("[build] " + what + " link imports " + x + ", which imports.rs does not state for the " + WASM_REGIME + " regime");
      for (const x of d.missing) console.error("[build] " + what + " link does not import " + x + ", which imports.rs states for the " + WASM_REGIME + " regime");
      return { label: what + " link", verdict: "DEFECT — " + d.extra.length + " import(s) the native host does not " +
                                               "define, " + d.missing.length + " entry(ies) it imports nothing for",
               code: 1, kind: STAGE_KIND.DEFECT };
    }
    console.log("[build] " + what + " link: imports exactly host/engine/src/imports.rs's " + WASM_REGIME + " regime");
  }
  const jci = wasmFunctionLocals(out.replace(/\.m?js$/, ".wasm"), "JS_CallInternal");
  console.log("[build] " + what + " link: JS_CallInternal declares " + jci + " wasm locals (measured "
              + WASM_JCI_LOCALS + ", bound " + WASM_JCI_LOCALS_MAX + ")");
  if (jci > WASM_JCI_LOCALS_MAX) {
    console.error("[build] " + what + " link: JS_CallInternal declares " + jci + " wasm locals, over its bound "
                  + WASM_JCI_LOCALS_MAX + ": a direct `goto` to one of its labels is the likely cause; write it JUMP");
    return { label: what + " link", verdict: "DEFECT — JS_CallInternal declares " + jci + " wasm locals, over "
                                             + WASM_JCI_LOCALS_MAX, code: 1, kind: STAGE_KIND.DEFECT };
  }
  console.log("[build] OK -> " + out);
  return { label: what + " link", verdict: "PASS", code: 0, kind: null };
}
unstampArtifact(SMOKE_JS);
const SMOKE_LINK = link("smoke", [ENTRY_SMOKE, ...SMOKE_UNITS, ENTRY_ABI].map((src) => mustObj(OBJ_OF, src)), LDFLAGS_SMOKE,
                         SMOKE_JS);
/* The smoke program states the revision it was built from, as the production artifact does, so the stage runner
   can tell this tree's smoke from one a previous build left. */
if (SMOKE_LINK.code === 0) stampArtifact(SMOKE_JS, STAMP_CONE, WASM_REGIME, intlEnvironment(wasmIntlHost()));
const ABI_LINK = ABI_LIST.code
  ? skipped("production ABI link", "the renderer ABI list and main.c's QJS_EXPORT bodies disagree, so this "
                                 + "link's --export= list is known wrong")
  : link("production ABI", [mustObj(OBJ_OF, ENTRY_ABI)], LDFLAGS_ABI, join(ABI_STAGE, "qjs.mjs"), true);

/* THE ARTIFACT RECORDS THE REVISION IT WAS BUILT FROM, because engine/solvergate.mjs runs this file and
   never compiles anything, so without a stamp the only question it could ask about the program was how old
   the FILE was. That answer is wrong in exactly the mode CLAUDE.md §Testing mandates: `git worktree add`
   writes every tracked file at the checkout instant, so in a frozen snapshot every source is newer than
   any artifact and the check reported a build OF that revision as stale against 600 sources, three minutes
   after the checkout. The stamp is computed by gate_revision.mjs itself rather than re-derived here, so
   what is written and what is checked are the same answer by construction. The cone is what this link
   actually compiled and not the whole tree, for the reason that file gives: another agent's driver edit is not
   a reason to distrust a JS-engine number.
   The cone is `STAMP_CONE`: SHARED_SOURCES compiles engine/qjs, engine/host and engine/lexbor/source.
   AND IT IS THIS CONE THAT MAY REFUSE WHERE THE NATIVE STAMP'S MAY NOT, which is not an inconsistency between
   the two sites but a difference in what a refusal can preserve: `nativeProgram` stamps a binary clang has
   ALREADY written, so refusing there would leave an unstamped artifact and nothing better; this gate stands in
   front of a rename, so refusing leaves the previous qjs.mjs AND the stamp that describes it. A gate is worth
   having exactly where there is a good state to keep.
   ONLY WHEN THAT LINK PRODUCED THE ARTIFACT: stamping after a failed link would mark whatever qjs.mjs a
   PREVIOUS build left on disk as belonging to this revision, which is §Testing's number about nothing with the
   stamp itself doing the lying. */
/* …AND THE STAMP NOW GATES THE INSTALL RATHER THAN MERELY RECORDING IT, WHICH IS THE DIFFERENCE BETWEEN A
   CHECK AND A COMMENT WITH A PIPELINE IN IT. `dirty` was computed here, written honestly, and consumed by
   NOTHING — so a build whose cone went dirty MID-RUN produced a correct record of that and published the
   artifact anyway, over the one path every driver reads. CLAUDE.md gives a publication the same gate as a
   destruction, and this is a publication into shared state.
   MEASURED, AND THE COORDINATOR DID IT: a build started while the cone was CLEAN — this file said so at its
   own first line — and a lane edited engine/host/solver mid-compile. The result was stamped `head <sha>`
   with FOUR dirty paths and installed, replacing a clean artifact under a census pass that was running. It
   was caught by a lane whose own copy of the install made the swap visible, NOT by anything here, and
   `git status` could never have shown it: these files are ignored, so the shared tree reported nothing.
   A CLEAN-AT-START CHECK CANNOT REPLACE THIS. The cone was clean when this build began; the dirt arrived
   during the compile, which is the normal case in a shared checkout and the whole reason the stamp is taken
   at the END. So the question is asked where the answer is final and acted on there.
   REFUSING LEAVES THE PREVIOUS ARTIFACT IN PLACE, which is the honest outcome and strictly better than what
   happened: the last artifact that passed this gate belongs to a revision and says which, whereas the one
   this build just made belongs to none. An absent result and a wrong one are different facts; so are a stale
   artifact that names its revision and a fresh one that cannot.
   A FROZEN SNAPSHOT IS STILL THE RULE AND THIS IS NOT A LICENCE TO SKIP IT — §Testing requires the gate to
   run from one, and a snapshot's cone cannot go dirty because nobody else is writing to it. This is the
   backstop for the case that already happened, not a second way to be right. */
if (ABI_LINK.code === 0) {
  const stageArtifact = join(ABI_STAGE, "qjs.mjs");
  /* `WASM_REGIME` AND NOT `"dev"`, BECAUSE THIS STAMP DESCRIBES THE WASM AND NOT THE VERDICT HOST. The two
     programs this invocation builds do not share the regime — see the `nativeProgram("none", "dev", "none")` call
     below, whose own comment states the consequence — so a stamp that named the run rather than the artifact
     would be false of one of them. It is derived from the flag list that compiled these objects, never from
     argv: see `regimeOf`. */
  const rev = stampArtifact(stageArtifact, STAMP_CONE, WASM_REGIME, intlEnvironment(wasmIntlHost()));
  /* THE SAME READING THE NATIVE LINK PRINTS, through `coneReading` rather than restated here — see its own
     header for why one fact may not have two spellings when one of them is a DECISION. */
  const why = coneReading(rev);
  if (why === null) {
    for (const f of ["qjs.mjs", "qjs.wasm", "qjs.mjs" + ".build.json"])
      if (existsSync(join(ABI_STAGE, f))) renameSync(join(ABI_STAGE, f), join(ABI_DIR, f));
    /* THE REGIME IS IN THE INSTALL LINE FOR THE REASON THE NATIVE TARGET PUTS IT IN A STAGE LABEL: a green
       line from a program with its invariants compiled out is a SMALLER claim than one from a program with
       them armed, and two claims of different size may not share a spelling. */
    console.log("[build] installed -> " + join(ABI_DIR, "qjs.mjs") + " (head " + rev.head + ", clean cone, "
                + WASM_REGIME + " asserts)");
  } else {
    console.error("[build] NOT INSTALLED — this artifact belongs to NO REVISION: " + why + ". It is staged at "
                  + stageArtifact + " with its stamp beside it, and " + join(ABI_DIR, "qjs.mjs")
                  + " still holds whatever last passed this gate. Read that file's own .build.json before "
                  + "quoting any number from it. To produce an installable artifact, build from a FROZEN "
                  + "SNAPSHOT (engine/frozen_snapshot.sh), whose cone no peer can write to.");
  }
}
/* EVERY STAGE STATES WHICH HOST IT RAN ON — see STAGE_HOST. The renderer ABI list READS main.c and the
   declaration beside it, so it is a SOURCE census and its finding is about the revision on every host; the
   two emcc links are the VEHICLE'S OWN MACHINERY, which nothing else in this tree asks about and which
   therefore decides, because a program that does not link for the shipped target is a fact about the
   revision and not a reading of one interleaving. */
const STAGES = [onHost(ABI_LIST, STAGE_HOST.SOURCE),
                onHost(SMOKE_LINK, STAGE_HOST.WASM),
                onHost(ABI_LINK, STAGE_HOST.WASM)];

/* `native-host`: the native host (the Rust crate host/) linted, compiled and installed beside the production ABI
   artifact. The native engine program its `--engine-native` runs is the `native` target's. */
if (NATIVE_HOST_MODE) {
  const label = "native host (" + WASM_REGIME + ")";
  if (ABI_LINK.code) STAGES.push(onHost(skipped(label, "the production ABI link did not link"), STAGE_HOST.WASM));
  else {
    const linked = buildNativeHost(ROOT, OBJ_STORE, WASM_REGIME === "dev", join(OUT, "apiclient-host"),
                                   join(ABI_DIR, "qjs.wasm"));
    STAGES.push(onHost(linked.ok ? { label, verdict: "PASS", code: 0, kind: null }
                                 : { label, verdict: "FAILED — " + linked.why, code: 1, kind: STAGE_KIND.DEFECT },
                       STAGE_HOST.WASM));
  }
  report(STAGES, [], ACT.COMPILE, REVISION, null);
}

/* The default build's native program, always in the dev regime: it is the gate suite's verdict host, and the
   DCHECKs are the gate, so `release` here changes the wasm artifact and not the program a verdict comes from. */
const NATIVE_BUILT = await nativeProgram("none", "dev", "none");
STAGES.push(onHost(NATIVE_BUILT.stage, STAGE_HOST.NATIVE));
console.log("[build] compiled, linked, stamped and installed; `node engine/stages.mjs gates` runs the gate suite " +
            "against what this installed, at a low priority and with no build slot.");
report(STAGES, [], ACT.COMPILE, REVISION, null);
