/* The targets engine/build.mjs produces and where it installs them, which engine/stages.mjs runs: the out
   directory's layout and the native target vocabulary, stated once for both entry points. */
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

export const ENGINE = dirname(fileURLToPath(import.meta.url));
export const HOST = join(ENGINE, "host");
export const ROOT = resolve(ENGINE, "..");
export const OUT = join(HOST, "out");
export const ABI_DIR = join(OUT, "abi");   // the installed production ABI module, which every driver and the native host load
/* THE PRODUCTION LINK LANDS HERE FIRST AND IS INSTALLED ONLY IF IT MAY BE. It used to be written STRAIGHT to
   the install directory, which made the build and the PUBLICATION one act: the moment emcc succeeded, the
   artifact every driver reads had been replaced, whatever the tree had done underneath. Inside out/, so it is
   ignored exactly as the rest of this directory is. */
export const ABI_STAGE = join(OUT, "stage-abi");
/* The smoke program: test_forced.c's fixture linked for the wasm vehicle, with its wasm beside it. */
export const SMOKE_JS = join(OUT, "qjs.js");
export const SMOKE_WASM = join(OUT, "qjs.wasm");
/* The pinned emsdk: emcc for the build, and the node every wasm program is spawned on. */
export const EMSDK = join(ENGINE, ".work", "emsdk");

/* ── WHAT EACH SANITIZER KIND IS, IN ONE TABLE ───────────────────────────────────────────────
   THREE FACTS ABOUT ONE KIND, AND THEY USED TO BE A TERNARY, A SECOND TERNARY AND A THIRD SPELLING IN argv.
   `kind === "leak" ? "lsan" : "asan"` answers "which runtime" for a CLOSED set of two by making every other
   value `asan`, so a third kind would have resolved SILENTLY to the wrong library and reported its absence
   under the wrong package name — the hand-copied-list defect this file warns about, in a conditional. The
   argv read below was the same list a third time. Here they are one row per kind, and the argv read is derived
   FROM this table, so a kind that is declared is selectable and a kind that is not declared cannot be asked
   for by accident.
   `lib` IS THE RUNTIME'S BASE NAME, which both arms of the resolver compose: clang's own compiler-rt as
   `libclang_rt.<lib>*` and the GCC installation's as `lib<lib>.so`. UBSan's compiler-rt file is
   `libclang_rt.ubsan_standalone-x86_64.a`, which that prefix matches.
   `deb` IS THE PACKAGE A READER HAS TO INSTALL, and it is per kind because gcc's sonames are: libasan8,
   liblsan0, libubsan1 for gcc-13. The ternary it replaces said `libasan8` or `lib<lib>0`, so ubsan would have
   been reported as `libubsan0`, which does not exist.
   `recovers` IS WHETHER A FINDING LETS THE PROGRAM CARRY ON, and it is the one field that decides whether this
   target is a GATE or a LOG. ASan and LSan abort; UBSan by DEFAULT prints `runtime error:` and CONTINUES, so a
   stage reading the child's exit code would score a run with real findings in it as a PASS — §Testing's
   red-verdict-as-furniture defect inverted, a GREEN verdict over a finding, which is strictly worse because
   nothing invites a reader to look. MEASURED on this box, one toy program, no pipe on the status read: with
   `-fno-sanitize-recover=undefined` a signed-overflow finding exits 1 and stops; without it the identical
   finding prints and the program exits 0 and keeps running; a clean run exits 0 either way, so the flag does
   not make everything red. The flag is CODEGEN — it selects the `__ubsan_handle_*_abort` handler variants over
   the plain ones — so it belongs in the compile flags and therefore in the object's name, which is where
   `nativeProgram` puts it. It is emitted only for the kinds that recover, so the `address` and `leak` flag sets
   are byte-identical to what they were and their objects keep their names. */
export const SAN_KIND = {
  /* `address` FIRST, because the argv read takes the first declared kind the command line names and the
     ternary it replaces preferred `address` over `leak`. `node engine/build.mjs native address leak` must keep
     answering `address`. */
  address:   { lib: "asan",  deb: "libasan8",  recovers: false },
  leak:      { lib: "lsan",  deb: "liblsan0",  recovers: false },
  undefined: { lib: "ubsan", deb: "libubsan1", recovers: true  },
};

/* The audit regime's code generation and the LLVM passes its link runs (engine/build.mjs `native audit`), shared
   with engine/dcheckgate.mjs's control compile so the control is read as the program is. `-O1` without its passes
   keeps the front end from marking every function optnone, which function-attrs skips; the value names stay so
   a report names the program's variables. inferattrs states the C library's effects, SROA makes a scalar local an
   SSA value, and function-attrs writes each function's `memory(...)` and per-parameter readonly/writeonly. */
export const AUDIT_CODEGEN = ["-O1", "-Xclang", "-disable-llvm-passes", "-fno-discard-value-names", "-emit-llvm"];
export const AUDIT_PASSES = "inferattrs,function(sroa),cgscc(function-attrs)";

/* The name of a native target, and the program's path in OUT. `instrument` is "reach" for the reach recorder's
   program and "none" otherwise; `regime` is check.h's "dev", "release" or "audit" (the IR engine/dcheckgate.mjs
   reads). The dev regime adds nothing to the name,
   so the default program keeps the path every driver taking a binary as argv[1] defaults to, and a new regime is a
   suffix rather than a rename. */
export function nativeTarget(kind, regime, instrument) {
  if (instrument !== "none" && instrument !== "reach")
    throw new Error(`[targets] the instrumentation ${JSON.stringify(instrument)} is "none" or "reach"`);
  if (kind !== "none" && !SAN_KIND[kind])
    throw new Error(`[targets] the sanitizer kind ${JSON.stringify(kind)} is "none" or one SAN_KIND declares`);
  if (instrument === "reach" && kind !== "none")
    throw new Error(`[targets] the reach program takes no sanitizer, and ${kind} was asked beside it`);
  if (regime !== "dev" && regime !== "release" && regime !== "audit")
    throw new Error(`[targets] the assertion regime ${JSON.stringify(regime)} is "dev", "release" or "audit"`);
  if (regime === "audit" && (kind !== "none" || instrument !== "none"))
    throw new Error(`[targets] the audit program is IR read by engine/dcheckgate.mjs and takes no instrument`);
  return (instrument === "reach" ? "reach" : kind) + (regime === "dev" ? "" : "-" + regime);
}
export const nativeProgramPath = (kind, regime, instrument) =>
  join(OUT, "qjs-native-" + nativeTarget(kind, regime, instrument));
