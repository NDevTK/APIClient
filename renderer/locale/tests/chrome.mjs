// Asks the Intl object of real Chrome for numbers or dates in formats at random and writes a line of each to a file: the format, the
// value and the parts.
//
//   node renderer/locale/tests/chrome.mjs <chrome> <numbers|dates|ranges> <file> [<count> <seed>]
import { execFileSync, spawn } from "node:child_process";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

const [chrome, kind, file, count = 700, seed = 1] = process.argv.slice(2);
const version = execFileSync(chrome, ["--version"], { encoding: "utf8" }).trim();

const ask = (kind, count, seed) => {
  const word = () => {
    seed = (seed + 0x9e3779b9) | 0;
    let z = Math.imul(seed ^ (seed >>> 16), 0x21f0aaad);
    z = Math.imul(z ^ (z >>> 15), 0x735a2d97);
    return (z ^ (z >>> 15)) >>> 0;
  };
  const upto = n => word() % n;
  const one = all => all[upto(all.length)];
  const often = "en-US en-GB de fr es ja zh ar hi pt-BR ru it ko tr pl nl sv id th vi uk he fa bn mr ta te cs el hu ro da fi nb".split(" ");
  const languages = "af am ar as az be bg bn bs ca cs cy da de el en es et eu fa fi fil fr ga gl gu he hi hr hu hy id is it ja ka kk km kn ko ky lo lt lv mk ml mn mr ms my nb ne nl or pa pl pt ro ru si sk sl sq sr sv sw ta te th tr uk ur uz vi zh zu de-CH de-AT en-IN en-ZA es-MX es-AR fr-CH fr-CA pt-PT zh-Hant ar-EG ar-SA sr-Latn uz-Cyrl en-CA nl-BE it-CH".split(" ").filter(tag => Intl.NumberFormat.supportedLocalesOf(tag).length);
  const number = () => {
    const size = 10 ** (upto(20) - 5);
    const v = one([() => upto(100000), () => upto(1000) / 100, () => (word() / 2 ** 32) * size, () => 10 ** upto(16), () => 9.995 * 10 ** upto(8), () => upto(5), () => one([0, -0, Infinity, NaN, 1e21, 1.005, 0.000001234])])();
    return upto(4) ? v : -v;
  };
  const options = () => {
    const of = {};
    const may = (name, all, of4 = 1) => { if (upto(4) < of4) of[name] = one(all); };
    of.style = one(["decimal", "decimal", "percent", "currency", "currency", "unit"]);
    if (of.style === "currency") {
      of.currency = one(["USD", "EUR", "JPY", "GBP", "CNY", "CHF", "INR", "KWD", "BRL", "SEK", "PLN", "XXX", "ILS", "SAR"]);
      may("currencyDisplay", ["code", "symbol", "narrowSymbol", "name"], 2);
      may("currencySign", ["accounting"]);
    }
    if (of.style === "unit") {
      of.unit = one(["kilometer", "kilometer-per-hour", "byte", "megabyte", "day", "hour", "second", "celsius", "percent", "liter", "gigabyte-per-second", "mile-per-gallon", "meter-per-second", "kilogram-per-meter", "degree", "foot", "month-per-year"]);
      may("unitDisplay", ["long", "short", "narrow"], 3);
    }
    may("notation", ["scientific", "engineering", "compact", "compact"]);
    may("compactDisplay", ["long"], 2);
    may("useGrouping", [false, "always", "min2", true]);
    may("signDisplay", ["always", "never", "exceptZero", "negative"]);
    may("minimumIntegerDigits", [1, 2, 5]);
    may("roundingMode", ["ceil", "floor", "expand", "trunc", "halfCeil", "halfFloor", "halfTrunc", "halfEven"]);
    may("trailingZeroDisplay", ["stripIfInteger"]);
    const least = upto(4), most = least + upto(4);
    if (upto(4) === 0) [of.minimumFractionDigits, of.maximumFractionDigits] = [least, most];
    else if (upto(4) === 0) [of.minimumSignificantDigits, of.maximumSignificantDigits] = [least + 1, most + 1];
    else if (upto(10) === 0) {
      [of.minimumFractionDigits, of.maximumFractionDigits, of.minimumSignificantDigits, of.maximumSignificantDigits] = [least, most, 1 + upto(2), 2 + upto(3)];
      of.roundingPriority = one(["morePrecision", "lessPrecision"]);
    } else if (upto(10) === 0) {
      [of.minimumFractionDigits, of.maximumFractionDigits] = [2, 2];
      of.roundingIncrement = one([1, 2, 5, 10, 20, 25, 50, 100, 200, 250, 500, 1000, 2000, 2500, 5000]);
    }
    may("numberingSystem", ["arab", "deva", "latn", "hanidec", "beng", "arabext", "fullwide"].slice(0, 7), upto(8) ? 0 : 4);
    return of;
  };
  const lines = [];
  const zones = Intl.supportedValuesOf("timeZone"), usual = "UTC America/New_York Europe/London Europe/Berlin Asia/Tokyo Asia/Kolkata America/Sao_Paulo Australia/Sydney +05:30 -03:00".split(" ");
  const date = () => {
    const of = {}, all = {
      weekday: ["narrow", "short", "long"], era: ["narrow", "short", "long"], year: ["2-digit", "numeric", "numeric", "numeric"], month: ["2-digit", "numeric", "narrow", "short", "long", "long"],
      day: ["2-digit", "numeric"], dayPeriod: ["narrow", "short", "long"], hour: ["2-digit", "numeric"], minute: ["2-digit", "numeric"], second: ["2-digit", "numeric"], fractionalSecondDigits: [1, 2, 3],
      timeZoneName: ["short", "long", "shortOffset", "longOffset"],
    };
    if (upto(3) === 0) {
      const widths = ["full", "long", "medium", "short"], which = upto(3);
      if (which !== 0) of.dateStyle = one(widths);
      if (which !== 1) of.timeStyle = one(widths);
    } else {
      const chance = { era: 8, dayPeriod: 10, fractionalSecondDigits: 10, timeZoneName: 5, weekday: 3, second: 3 };
      const [hasDate, hasTime] = one([[1, 0], [1, 0], [0, 1], [1, 1]]);
      for (const [name, values] of Object.entries(all)) {
        const isOfTime = ["dayPeriod", "hour", "minute", "second", "fractionalSecondDigits"].includes(name);
        if ((isOfTime ? hasTime : hasDate || name === "timeZoneName") && upto(chance[name] ?? 2) === 0) of[name] = one(values);
      }
    }
    if (upto(6) === 0) of.hour12 = !!upto(2);
    else if (upto(6) === 0) of.hourCycle = one(["h11", "h12", "h23", "h24"]);
    if (upto(2) === 0) of.calendar = one(Intl.supportedValuesOf("calendar"));
    of.timeZone = one(upto(2) ? usual : zones);
    if (upto(20) === 0) of.numberingSystem = one(["arab", "deva", "latn"]);
    return of;
  };
  if (kind === "ranges") {
    for (let i = 0; i < count; i++) {
      const tag = one(upto(2) ? often : languages), given = date();
      const format = new Intl.DateTimeFormat(tag, given), of = format.resolvedOptions();
      const from = upto(4) ? word() * 512 : 864e5 * upto(20000) + 36e5 * upto(24);
      const to = from + (upto(8) ? 1 : -1) * one([1, 7e3, 13e4, 5e6, 5e7, 2e8, 3e9, 4e10, 9e11]) * (1 + upto(5));
      const parts = format.formatRangeToParts(from, to).map(part => `${part.type} ${part.value} ${part.source}`).join("|");
      lines.push([JSON.stringify([tag, given]), Object.entries(given).flat().join(" "), Object.entries(of).flat().join(" "), `${from} ${to}`, parts].join("\t"));
    }
    return lines.join("\n");
  }
  if (kind === "dates") {
    for (let i = 0; i < count; i++) {
      const tag = one(upto(2) ? often : languages), given = date();
      const format = new Intl.DateTimeFormat(tag, given), of = format.resolvedOptions();
      const time = upto(4) ? word() * 512 : upto(2) ? 864e5 * upto(20000) + 36e5 * upto(24) : -word() * 16384;
      const parts = format.formatToParts(time).map(part => `${part.type} ${part.value}`).join("|");
      lines.push([JSON.stringify([tag, given]), Object.entries(given).flat().join(" "), Object.entries(of).flat().join(" "), String(time), parts].join("\t"));
    }
    return lines.join("\n");
  }
  for (let i = 0; i < count; i++) {
    const tag = one(upto(2) ? often : languages);
    const format = new Intl.NumberFormat(tag, options());
    const of = format.resolvedOptions();
    const v = number();
    const names = ["locale", "numberingSystem", "style", "currency", "currencyDisplay", "currencySign", "unit", "unitDisplay", "notation", "compactDisplay", "useGrouping", "signDisplay", "minimumIntegerDigits",
      "minimumFractionDigits", "maximumFractionDigits", "minimumSignificantDigits", "maximumSignificantDigits", "roundingPriority", "roundingIncrement", "roundingMode", "trailingZeroDisplay"];
    const parts = format.formatToParts(v).map(part => `${part.type} ${part.value}`).join("|");
    lines.push([...names.map(name => String(of[name] ?? "")), Object.is(v, -0) ? "-0" : String(v), parts].join("\t"));
  }
  return lines.join("\n");
};

const directory = mkdtempSync(join(tmpdir(), "intl-"));
try {
  writeFileSync(join(directory, "page.html"), `<!doctype html><meta charset=utf-8><pre></pre><script>document.querySelector("pre").textContent = (${ask})(${JSON.stringify(kind)}, ${count}, ${seed});</script>`);
  const flags = ["--headless", "--no-sandbox", "--disable-gpu", `--user-data-dir=${join(directory, "profile")}`,
    "--host-resolver-rules=MAP * 127.0.0.1", "--dump-dom", `file://${join(directory, "page.html")}`];
  const child = spawn(chrome, flags, { stdio: ["ignore", "pipe", "ignore"], env: { ...process.env, TZ: "UTC" } });
  const parts = [];
  for await (const part of child.stdout) parts.push(part);
  const text = Buffer.concat(parts).toString().match(/<pre>([^]*?)<\/pre>/)[1].replaceAll("&nbsp;", "\u00a0").replaceAll("&lt;", "<").replaceAll("&gt;", ">").replaceAll("&amp;", "&");
  writeFileSync(file, `# ${version}\n${text}\n`);
  console.log(`${text.split("\n").length} lines`);
} finally {
  rmSync(directory, { recursive: true, force: true });
}
