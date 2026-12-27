// Asks Intl.Collator of real Chrome for the order of two texts at random and writes a line of each to a file: the locale, the options,
// the two texts and the answer.
//
//   node renderer/locale/tests/order.mjs <chrome> <file> <count> <seed>
import { execFileSync } from "node:child_process";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
const [chrome, file, count, seed] = process.argv.slice(2);
const ask = (count, seed) => {
  const word = () => {
    seed = (seed + 0x9e3779b9) | 0;
    let z = Math.imul(seed ^ (seed >>> 16), 0x21f0aaad);
    z = Math.imul(z ^ (z >>> 15), 0x735a2d97);
    return (z ^ (z >>> 15)) >>> 0;
  };
  const upto = n => word() % n;
  const one = all => all[upto(all.length)];
  const often = "en-US en-GB de fr es ja zh ar hi pt-BR ru it ko tr pl nl sv id th vi uk he fa bn mr ta te cs el hu ro da fi nb fr-CA zh-TW zh-Hant et hr lt lv sk sl sq sr is cy bg ca az be km my si bo kn ml gu pa or".split(" ").filter(tag => Intl.Collator.supportedLocalesOf(tag).length);
  const range = (from, to) => String.fromCodePoint(from + upto(to - from + 1));
  const letters = [() => range(0x61, 0x7a), () => range(0x41, 0x5a), () => range(0x20, 0x7e), () => range(0x30, 0x39), () => range(0xa0, 0x17f), () => range(0x300, 0x30c), () => one(["ch", "Ch", "CH", "ll", "aa", "AA", "dž", "Dz", "ngh", "ß", "æ", "œ", "ij", "lj", "cs", "ddz", "Å", "ö", "ü"]),
    () => range(0x180, 0x24f), () => range(0x1e00, 0x1eff), () => range(0x370, 0x3ff), () => range(0x400, 0x4ff), () => range(0x5d0, 0x5ea), () => range(0x620, 0x66f), () => range(0x905, 0x94d), () => range(0xe01, 0xe4e), () => range(0x3041, 0x30fe), () => one([..."ぁあかがアァカガーゝゞヽ々ｱｶﾞ"]), () => range(0x4e00, 0x9fff), () => range(0xac00, 0xd7a3), () => range(0x2010, 0x2060), () => range(0x20a0, 0x2200), () => range(0x980, 0xd7f), () => range(0x1f600, 0x1f650), () => range(0x20000, 0x2a6d0), () => range(0xe80, 0x109f), () => range(0x3400, 0x4db5)];
  // The kinds of letters that a language has beside Latin ones.
  const own = { ja: [15, 16, 17], zh: [17, 25], "zh-TW": [17], "zh-Hant": [17], ko: [18, 17], th: [14], ar: [12], fa: [12], hi: [13], mr: [13], ru: [10], uk: [10], sr: [10], bg: [10], be: [10], el: [9], he: [11] };
  const lines = [];
  for (let i = 0; i < count; i++) {
    const tag = one(often), options = {};
    if (upto(4) === 0) options.sensitivity = one(["base", "accent", "case", "variant"]);
    if (upto(5) === 0) options.numeric = true;
    if (upto(6) === 0) options.caseFirst = one(["upper", "lower", "false"]);
    if (upto(6) === 0) options.ignorePunctuation = !!upto(2);
    if (upto(12) === 0) options.usage = "search";
    if (tag === "de" && upto(4) === 0) options.collation = "phonebk";
    if (tag === "es" && upto(4) === 0) options.collation = "trad";
    const kinds = [0, 0, 1, one([2, 3, 4, 5, 6]), one([2, 4, 5, 6]), ...(own[tag] ?? [6, 4]), ...(own[tag] ?? [6]), upto(letters.length)];
    const text = n => Array.from({ length: n }, () => letters[one(kinds)]()).join("");
    let a = text(1 + upto(5)), b;
    if (upto(3)) {
      const all = [...a];
      const at = upto(all.length);
      const how = upto(5);
      if (how === 0) all[at] = letters[one(kinds)]();
      else if (how === 1) all[at] = all[at].toUpperCase();
      else if (how === 2) all.splice(at, 0, letters[one(kinds)]());
      else if (how === 3) all[at] = all[at].normalize("NFD").slice(0, 1);
      else [all[at], all[0]] = [all[0], all[at]];
      b = all.join("");
    } else b = text(1 + upto(5));
    if (/[\t\n\r]/.test(a + b)) continue;
    lines.push([tag, Object.entries(options).flat().join(" "), JSON.stringify(a), JSON.stringify(b), new Intl.Collator(tag, options).compare(a, b)].join("\t"));
  }
  return lines.map(line => encodeURIComponent(line)).join("\n");
};
const directory = mkdtempSync(join(tmpdir(), "order-"));
try {
  writeFileSync(join(directory, "page.html"), `<!doctype html><meta charset=utf-8><pre></pre><script>document.querySelector("pre").textContent = (${ask})(${count}, ${seed});</script>`);
  const page = execFileSync(chrome, ["--headless", "--no-sandbox", "--disable-gpu", `--user-data-dir=${join(directory, "profile")}`, "--host-resolver-rules=MAP * 127.0.0.1", "--dump-dom", `file://${join(directory, "page.html")}`], { encoding: "utf8", maxBuffer: 1 << 28, stdio: ["ignore", "pipe", "ignore"] });
  writeFileSync(file, page.match(/<pre>([^]*?)<\/pre>/)[1].split("\n").map(decodeURIComponent).join("\n") + "\n");
} finally {
  rmSync(directory, { recursive: true, force: true });
}
