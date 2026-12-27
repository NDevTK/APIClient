// Asks real Chrome's Temporal for every year of every calendar, and writes the tables of the years that no rule gives, in
// src/calendar/tables.rs, and of all years what tests/years.rs compares them by: tests/years.txt, with a line for each calendar of the
// first year, the last one, and a sum over the first day of each, its leap month and the lengths of its months.
//
//   node renderer/locale/tests/years.mjs <chrome>
import { execFileSync, spawn } from "node:child_process";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import { join } from "node:path";

const [chrome] = process.argv.slice(2);
const version = execFileSync(chrome, ["--version"], { encoding: "utf8" }).trim();
const CALENDARS = ["buddhist", "chinese", "coptic", "dangi", "ethioaa", "ethiopic", "gregory", "hebrew", "indian", "islamic-civil", "islamic-tbla", "islamic-umalqura", "japanese", "persian", "roc"];

function ask(calendar, tables) {
  const day = date => { const { year, month, day } = date.withCalendar("iso8601"), time = new Date(0); time.setUTCFullYear(year, month - 1, day); return time.getTime() / 864e5; };
  const first = year => { try { return Temporal.PlainDate.from({ calendar, year, month: 1, day: 1 }, { overflow: "reject" }); } catch { return undefined; } };
  let year = Temporal.PlainDate.from("-271821-04-19").withCalendar(calendar).year, sum = 0x811C9DC5;
  while (!first(year)) year++;
  const from = year, rows = [], [least, most] = tables ?? [];
  const add = byte => { sum = Math.imul(sum ^ byte, 0x01000193); };
  for (let date; date = first(year); year++) {
    // The last one may not reach to its end.
    if (!first(year + 1)) break;
    const lengths = [], begins = day(date);
    let leap = 0;
    for (let month = 1; month <= date.monthsInYear; month++) {
      const of = Temporal.PlainDate.from({ calendar, year, month, day: 1 });
      if (of.monthCode.endsWith("L")) leap = month;
      lengths.push(of.daysInMonth);
    }
    [begins, begins >> 8, begins >> 16, begins >> 24, leap, ...lengths].forEach(byte => add(byte & 255));
    if (year >= least && year <= most) rows.push([begins, leap, ...lengths]);
  }
  return { from, to: year - 1, sum: sum >>> 0, rows };
}

const tabled = { chinese: [1900, 2102], dangi: [1900, 2102], "islamic-umalqura": [1300, 1600] };
// Each in a browser of its own: one does not give back what so many dates took before it ends.
const all = {};
for (const of of CALENDARS) {
  const page = `<!doctype html><script>fetch("/", { method: "POST", body: JSON.stringify((${ask})(${JSON.stringify(of)}, ${JSON.stringify(tabled[of] ?? null)})) });</script>`;
  let answered;
  const answer = new Promise(resolve => { answered = resolve; });
  const server = createServer((request, response) => {
    if (request.method !== "POST") return response.setHeader("content-type", "text/html").end(page);
    const parts = [];
    request.on("data", part => parts.push(part)).on("end", () => { response.end(); answered(JSON.parse(Buffer.concat(parts))); });
  }).listen(0, "127.0.0.1");
  await new Promise(resolve => server.on("listening", resolve));
  const profile = mkdtempSync(join(tmpdir(), "years-"));
  const browser = spawn(chrome, ["--headless", "--no-sandbox", "--no-first-run", `--user-data-dir=${profile}`, "--host-resolver-rules=MAP * ~NOTFOUND, EXCLUDE 127.0.0.1", `http://127.0.0.1:${server.address().port}/`], { stdio: "ignore" });
  all[of] = await answer;
  const gone = new Promise(resolve => browser.on("exit", resolve));
  browser.kill();
  await gone;
  server.closeAllConnections();
  server.close();
  rmSync(profile, { recursive: true, force: true, maxRetries: 5 });
}

const here = path => new URL(path, import.meta.url);
writeFileSync(here("years.txt"), `# ${version}\n${CALENDARS.map(of => `${of} ${all[of].from} ${all[of].to} ${all[of].sum}\n`).join("")}`);
const bits = lengths => lengths.reduce((all, length, i) => all | (length - 29) << i, 0);
const table = (name, type, of) => {
  let lines = "", line = "   ";
  for (const v of of) { const next = ` ${v},`; if (line.length + next.length > 100) { lines += `${line}\n`; line = "   "; } line += next; }
  return `pub const ${name}: [${type}; ${of.length}] = [\n${lines}${line}\n];\n`;
};
const moons = of => all[of].rows.map(([begins, leap, ...lengths], i) => (begins - Date.UTC(1900 + i, 0, 1) / 864e5) * 2 ** 17 + leap * 2 ** 13 + bits(lengths));
writeFileSync(here("../src/calendar/tables.rs"), `//! What tests/years.mjs writes: the years that no rule gives.\n
/// Of the Chinese calendar from 1900 on: \`years::in_table\`.\n${table("CHINESE", "u32", moons("chinese"))}
/// The same of the Korean one.\n${table("DANGI", "u32", moons("dangi"))}
/// Of the calendar of Umm al-Qura from 1300 on, a bit for each month of 30 days.\n${table("UMALQURA", "u16", all["islamic-umalqura"].rows.map(([, , ...lengths]) => bits(lengths)))}`);
