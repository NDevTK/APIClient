/* The interpreter's mark (docs/renderer-design.md §6): each loop of this directory on the C engine and on this one, in
   turn, in processor time. The mark is a ratio of at most 1.3.

     node renderer/js/bench/compare.mjs --objects <directory> [--runs 2] [name...]

   The C engine is compiled into the directory once a revision of engine/qjs, with the flags of engine/build.mjs's native release build. */
import { execFileSync } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, readdirSync } from "node:fs";
import { basename, dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const HERE = dirname(fileURLToPath(import.meta.url));
const QJS = resolve(HERE, "../../../engine/qjs");
const args = process.argv.slice(2);
const option = (name, otherwise) => {
  const at = args.indexOf(name);
  return at < 0 ? otherwise : args.splice(at, 2)[1];
};
const kept = option("--objects");
const runs = Number(option("--runs", "2"));
if (!kept) throw new Error("--objects <directory> says where the C engine's objects are kept");
const objects = join(kept, execFileSync("git", ["rev-parse", "HEAD:engine/qjs"], { cwd: HERE, encoding: "utf8" }).slice(0, 12));
mkdirSync(objects, { recursive: true });

const run = (program, rest, options) => execFileSync(program, rest, { encoding: "utf8", stdio: ["ignore", "pipe", "inherit"], ...options });
const flags = ["-O1", "-g1", "-fno-omit-frame-pointer", "-w", "-DNDEBUG", "-DAPICLIENT_DEV=0", "-D_GNU_SOURCE",
  '-DCONFIG_VERSION="bench"', "-DENABLE_DUMPS", "-I."];
const units = ["quickjs", "libregexp", "libunicode", "dtoa", "quickjs-libc"].map((name) => {
  const object = join(objects, `${name}-O1.o`);
  if (!existsSync(object)) run("clang", ["-c", ...flags, `${name}.c`, "-o", object], { cwd: QJS });
  return object;
});
const c = join(objects, "bench-c");
run("clang", [...flags, join(HERE, "run.c"), ...units, "-o", c, "-lm", "-lpthread", "-ldl"], { cwd: QJS });
run("cargo", ["build", "--release", "--quiet", "--example", "bench", "-p", "renderer-js"], { cwd: resolve(HERE, "../..") });
const target = process.env.CARGO_TARGET_DIR ?? resolve(HERE, "../../target");
const rust = join(target, "release/examples/bench");

const load = () => readFileSync("/proc/loadavg", "utf8").split(" ").slice(0, 3).join(" ");
const names = args.length ? args : readdirSync(HERE).filter((name) => name.endsWith(".js"));
console.log(`load ${load()}`);
for (const name of names.map((name) => join(HERE, `${basename(name, ".js")}.js`))) {
  const times = [[], []], outputs = [];
  for (let i = 0; i < runs; i++) {
    [c, rust].forEach((program, engine) => {
      const lines = run(program, [name]).trimEnd().split("\n");
      times[engine].push(parseFloat(lines.pop()));
      outputs.push(lines.join("\n"));
    });
  }
  if (new Set(outputs).size !== 1) throw new Error(`${name}: the engines print different results: ${outputs.join(" | ")}`);
  const least = times.map((all) => Math.min(...all));
  const show = (all) => all.map((t) => t.toFixed(0).padStart(6)).join("");
  console.log(`${basename(name, ".js").padEnd(14)} C${show(times[0])} ms  Rust${show(times[1])} ms  ${(least[1] / least[0]).toFixed(2)}`);
}
console.log(`load ${load()}`);
