// Asks the Math object of real Chrome for its functions at random arguments, hard ones and the ends of their ranges, and writes
// what they gave to chrome.txt, or to a file with as many arguments to each function as are asked for: a line each of the name,
// the arguments and the result, a double as its bits in hexadecimal, and a result that is no number as `nan`.
//
//   node math/tests/chrome.mjs <chrome> [<file> <count> <seed>]
import { execFileSync, spawn } from "node:child_process";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const [chrome, file, count = 60, seed = 1] = process.argv.slice(2);
const version = execFileSync(chrome, ["--version"], { encoding: "utf8" }).trim();

const ask = (count, seed) => {
  const view = new DataView(new ArrayBuffer(8));
  const hex = v => {
    if (v !== v) return "nan";
    view.setFloat64(0, v);
    return view.getBigUint64(0).toString(16);
  };
  // The generator of splitmix32, so that the arguments are the same every time.
  const word = () => {
    seed = (seed + 0x9e3779b9) | 0;
    let z = Math.imul(seed ^ (seed >>> 16), 0x21f0aaad);
    z = Math.imul(z ^ (z >>> 15), 0x735a2d97);
    return (z ^ (z >>> 15)) >>> 0;
  };
  const upto = n => word() % n;
  const share = () => (word() * 2097152 + (word() >>> 11)) / 9007199254740992;
  const sign = () => (word() & 1 ? 1 : -1);
  const twos = (from, to) => (1 + share()) * 2 ** (from + upto(to - from + 1));
  const bits = () => {
    view.setUint32(0, word());
    view.setUint32(4, word());
    return view.getFloat64(0);
  };
  const near = v => v * (1 + (upto(9) - 4) * 2 ** -52);
  const ends = [0, -0, 1, -1, 2, 0.5, -0.5, 1 / 3, 1e300, 1e-300, 5e-324, -5e-324, 2 ** -1022, 1.7976931348623157e308, Infinity, -Infinity, NaN];
  // What each function is asked beside `ends`: the range in which it does something, and a list or a rule for its hard arguments.
  const turns = () => near((1 + upto(1 << upto(20))) * Math.PI / 2) * sign();
  const angle = () => [() => sign() * twos(-30, 4), () => sign() * twos(-1, 60), () => sign() * twos(0, 1023), turns][upto(4)]();
  const power = () => [() => sign() * twos(-60, 9), () => sign() * 760 * share(), () => near(upto(2000) - 1000) * Math.LN2][upto(3)]();
  const above = () => [() => twos(-1074, 1023), () => twos(-3, 3), () => 1 + sign() * twos(-54, -2), () => 2 ** (upto(2000) - 1000), () => 10 ** upto(300)][upto(5)]();
  const side = () => sign() * [() => share(), () => twos(-30, -1), () => 1 - twos(-54, -2)][upto(3)]();
  const any = () => sign() * [() => twos(-30, 10), () => twos(-1074, 1023)][upto(2)]();
  const one = {
    exp: power, expm1: power, sinh: power, cosh: power, tanh: () => sign() * twos(-30, 5),
    log: above, log2: above, log10: above, log1p: () => [() => above(), side][upto(2)](),
    sin: angle, cos: angle, tan: angle, asin: side, acos: side, atan: any, asinh: any, atanh: side,
    acosh: () => [() => 1 + twos(-52, 3), () => twos(0, 1023)][upto(2)](), cbrt: () => [any, () => upto(1 << 17) ** 3][upto(2)](),
  };
  const pairs = {
    pow: () => [
      () => [twos(-1074, 1023), sign() * twos(-10, 4)],
      () => [1 + sign() * twos(-50, -1), sign() * twos(0, 50)],
      () => [sign() * (upto(1 << 27) | 1), 2 + upto(4)],
      () => [sign() * twos(-3, 3), sign() * upto(1100)],
      () => [(upto(1 << 20) | 1) ** 2 * 2 ** (2 * upto(20)), sign() * (upto(8) + 0.5)],
      () => [10, upto(640) - 330],
      () => [bits(), bits()],
    ][upto(7)](),
    atan2: () => [() => [any(), any()], () => [sign() * twos(-2, 2), sign() * twos(-2, 2)], () => [upto(9) - 4, upto(9) - 4]][upto(3)](),
  };
  const lines = [];
  for (const [name, next] of Object.entries(one)) {
    const all = [...ends, ...Array.from({ length: count }, next)];
    for (const v of all) lines.push(`${name} ${hex(v)} ${hex(Math[name](v))}`);
  }
  for (const [name, next] of Object.entries(pairs)) {
    const all = [...ends.flatMap(a => ends.map(b => [a, b])), ...Array.from({ length: 3 * count }, next)];
    for (const [a, b] of all) lines.push(`${name} ${hex(a)} ${hex(b)} ${hex(Math[name](a, b))}`);
  }
  return lines.join("\n");
};

const directory = mkdtempSync(join(tmpdir(), "math-"));
try {
  writeFileSync(join(directory, "page.html"), `<!doctype html><pre></pre><script>document.querySelector("pre").textContent = (${ask})(${count}, ${seed});</script>`);
  const flags = ["--headless", "--no-sandbox", "--disable-gpu", `--user-data-dir=${join(directory, "profile")}`,
    "--host-resolver-rules=MAP * 127.0.0.1", "--dump-dom", `file://${join(directory, "page.html")}`];
  const child = spawn(chrome, flags, { stdio: ["ignore", "pipe", "ignore"] });
  const parts = [];
  for await (const part of child.stdout) parts.push(part);
  const text = Buffer.concat(parts).toString().match(/<pre>([^]*?)<\/pre>/)[1];
  writeFileSync(file ?? fileURLToPath(new URL("chrome.txt", import.meta.url)), `# ${version}\n${text}\n`);
  console.log(`${text.split("\n").length} results`);
} finally {
  rmSync(directory, { recursive: true, force: true });
}
