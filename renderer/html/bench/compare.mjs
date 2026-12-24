/* The parser's mark (docs/renderer-design.md §6): each page given parsed by Lexbor and by this crate, in turn, in processor
   time. The mark is a ratio of at most 1.

     node renderer/html/bench/compare.mjs --objects <directory> [--optimize 1] [--runs 2] <page.html>...

   Lexbor is compiled into the directory once a revision, with the flags of engine/build.mjs's native release build. This
   crate's time has the decoding of the page's bytes in it; Lexbor reads them as they are. */
import { execFileSync, spawnSync } from "node:child_process";
import { existsSync, mkdirSync, readFileSync } from "node:fs";
import { basename, dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const HERE = dirname(fileURLToPath(import.meta.url));
const ENGINE = resolve(HERE, "../../../engine");
const args = process.argv.slice(2);
const option = (name, otherwise) => {
  const at = args.indexOf(name);
  return at < 0 ? otherwise : args.splice(at, 2)[1];
};
const kept = option("--objects"), optimize = option("--optimize", "1"), runs = Number(option("--runs", "2"));
if (!kept || !args.length) throw new Error("usage: compare.mjs --objects <directory> [--optimize 1] [--runs 2] <page.html>...");

const git = (...rest) => execFileSync("git", rest, { cwd: ENGINE, encoding: "utf8" });
const objects = join(resolve(kept), `lexbor-${git("rev-parse", "HEAD:engine/lexbor").slice(0, 12)}-O${optimize}`);
const run = (program, rest, options) => execFileSync(program, rest, { encoding: "utf8", stdio: ["ignore", "pipe", "inherit"], ...options });
const include = [join(ENGINE, "lexbor/source"), join(ENGINE, "qjs"), join(ENGINE, "host")].flatMap((d) => ["-I", d]);
const flags = [`-O${optimize}`, "-g1", "-fno-omit-frame-pointer", "-w", "-DNDEBUG", "-DAPICLIENT_DEV=0", "-D_GNU_SOURCE", ...include];
const archive = join(objects, "lexbor.a");
if (!existsSync(archive)) {
  mkdirSync(objects, { recursive: true });
  const sources = git("ls-files", "lexbor/source").trim().split("\n").filter((f) => f.endsWith(".c"));
  const names = sources.map((source, i) => {
    run("clang", ["-c", ...flags, join(ENGINE, source), "-o", join(objects, `${i}.o`)]);
    return `${i}.o`;
  });
  run("ar", ["rcs", archive, ...names], { cwd: objects });
}
const c = join(objects, "parse-c");
run("clang", [...flags, join(HERE, "parse.c"), archive, "-lm", "-o", c]);
run("cargo", ["build", "--release", "--quiet", "--example", "parse", "-p", "renderer-html"], { cwd: resolve(HERE, "../..") });
const rust = join(process.env.CARGO_TARGET_DIR ?? resolve(HERE, "../../target"), "release/examples/parse");

const load = () => readFileSync("/proc/loadavg", "utf8").split(" ").slice(0, 3).join(" ");
console.log(`load ${load()}`);
for (const page of args) {
  const rows = [[], []];
  for (let i = 0; i < runs; i++) {
    [c, rust].forEach((program, engine) => {
      const row = spawnSync(program, [page], { encoding: "utf8" });
      if (row.status !== 0) throw new Error(`${program} ${page}: ${row.stderr}`);
      rows[engine].push(row.stdout.trim());
    });
  }
  const least = rows.map((all) => Math.min(...all.map(parseFloat)));
  const size = readFileSync(page).length;
  console.log(`${basename(page)} ${Math.round(size / 1024)} KB  C ${rows[0].at(-1)}  Rust ${rows[1].at(-1)}  ${(least[1] / least[0]).toFixed(2)}`);
}
console.log(`load ${load()}`);
