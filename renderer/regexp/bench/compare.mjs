/* The matcher's speed: every match of each pattern of patterns.tsv in one text, on the C engine and on this one in turn, in
   processor time.

     node renderer/regexp/bench/compare.mjs <bench-c> <text file> [--times 5]

   `bench-c` is what renderer/js/bench/compare.mjs links from the C engine in its directory. Its time holds the calls of `exec`,
   which are few beside the search. */
import { execFileSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const HERE = dirname(fileURLToPath(import.meta.url));
const [c, file, , count = "5"] = process.argv.slice(2);
if (!file) throw new Error("usage: compare.mjs <C program> <text file> [--times 5]");
const run = (program, rest, options) => execFileSync(program, rest, { encoding: "utf8", stdio: ["ignore", "pipe", "inherit"], ...options });
const build = JSON.parse(run("cargo", ["build", "-q", "--release", "--example", "matches", "--message-format", "json"], { cwd: HERE })
  .split("\n").find((l) => l.includes('"executable":"') && l.includes("matches")));
const text = readFileSync(file, "utf8"), dir = mkdtempSync(join(tmpdir(), "regexp-bench-"));
let sum = 0, rows = 0;
for (const row of readFileSync(join(HERE, "patterns.tsv"), "utf8").split("\n").filter(Boolean)) {
  const [name, pattern, flags] = row.split("\t");
  const script = join(dir, `${name}.js`);
  writeFileSync(script, `(function () { var t = ${JSON.stringify(text)}, n = 0; for (var i = 0; i < ${count}; i++) {
    var re = new RegExp(${JSON.stringify(pattern)}, ${JSON.stringify(`${flags}g`)}), m;
    while ((m = re.exec(t))) { n++; if (m[0] === "") re.lastIndex++; } } print(n); })();`);
  const best = { c: Infinity, rust: Infinity };
  let found, work;
  for (let i = 0; i < 3; i++) {
    const theirs = run(resolve(c), [script]).trim().split(/\s+/);
    const ours = run(build.executable, [resolve(file), pattern, flags]).trim().split(" ");
    theirs[0] = String(theirs[0] / count);
    if (theirs[0] !== ours[0]) throw new Error(`${name}: ${theirs[0]} matches in C, ${ours[0]} here`);
    [found, work] = [ours[0], Number(ours[2])];
    best.c = Math.min(best.c, Number(theirs.at(-2)) / count);
    best.rust = Math.min(best.rust, Number(ours[1]));
  }
  const ratio = best.rust / best.c;
  sum += Math.log(ratio), rows++;
  console.log(`${name.padEnd(14)} ${found.padStart(8)} matches  C ${best.c.toFixed(2).padStart(8)} ms  Rust ${best.rust.toFixed(2).padStart(8)} ms  ${
    ratio.toFixed(2).padStart(6)} times  ${(best.rust * 1e6 / work).toFixed(1).padStart(5)} ns a unit of work`);
}
rmSync(dir, { recursive: true });
console.log(`mean ${Math.exp(sum / rows).toFixed(2)} times the C engine's processor time; load ${readFileSync("/proc/loadavg", "utf8").trim()}`);
