/* Where a fixture row sits in its page, so a zero can be asked against reach before it is asked about a mechanism:
 * a row whose statement the run never reached reads like a row whose mechanism is missing.
 *
 *   node engine/rowpos.mjs [--after <file>:<line>] [--rows a,b,c]
 *
 * It prints every row it can place, in page order, with the character offset of the first page line that
 * mentions the row's KEY; a row is placed in the first page, in file order, that mentions its key. `--after`
 * splits the list at a source line of the page file named.
 *
 * It places a row by its KEY (`{ "name", pred, "KEY", SESS_… }`), which is what the page contains; the row's
 * name usually appears nowhere in it. Offsets decode C escapes, and each page's total is printed so an offset
 * can be checked against it. It prints no verdict and no expected set.
 */
import fs from "node:fs";
import { fileURLToPath } from "node:url";
import { dirname, join, relative } from "node:path";

const HOST = join(dirname(fileURLToPath(import.meta.url)), "host");
const FIXTURE = join(HOST, "fixture");
const read = (path) => ({ path: relative(join(HOST, "..", ".."), path), lines: fs.readFileSync(path, "utf8").split("\n") });
/* The pages are the HTML_* literals: test_forced.c's own and every fixture/<doc>.h's. The rows are declared in
   test_forced.c, test_forced_rows.c and every fixture/<doc>.c. */
const pageFiles = [join(HOST, "test_forced.c"), ...fs.readdirSync(FIXTURE).filter((f) => f.endsWith(".h")).sort().map((f) => join(FIXTURE, f))].map(read);
const rowFiles = [join(HOST, "test_forced.c"), join(HOST, "test_forced_rows.c"),
                  ...fs.readdirSync(FIXTURE).filter((f) => f.endsWith(".c")).sort().map((f) => join(FIXTURE, f))].map(read);

/* A page is one C string concatenation, or a macro call that builds one: its declaration line, then the lines up
   to the one ending in `;`. A row
   placed in one page has no position in the others, so offsets and totals are per page. */
const docs = [];
for (const f of pageFiles) {
  const lines = f.lines;
  for (let open = 0; open < lines.length; open++) {
    const m = /^static const char (?:\*\s*)?(HTML_[A-Z0-9_]+)(?:\[\])?\s*=/.exec(lines[open]);
    if (!m) continue;
    let close = -1;
    for (let i = open; i < lines.length; i++) if (/;\s*$/.test(lines[i])) { close = i; break; }
    if (close < 0) throw new Error(`${m[1]}'s literal in ${f.path} has no closing \`;\``);
    docs.push({ name: m[1], file: f.path, lines, open, close });
  }
}
if (!docs.length) throw new Error("no page literal found in test_forced.c or fixture/*.h, so this tool would place nothing");

/* Character offset per source line, decoding the escapes a raw byte count would miscount. Only the quoted
   run of each line contributes — a `/* … *\/` comment between segments is source and not document. */
for (const d of docs) {
  d.off = new Map();
  d.total = 0;
  for (let i = d.open; i <= d.close; i++) {
    d.off.set(i + 1, d.total);                 /* 1-based source line -> offset BEFORE this line's bytes */
    for (const m of d.lines[i].matchAll(/"((?:[^"\\]|\\.)*)"/g))
      d.total += m[1].replace(/\\x[0-9a-fA-F]{2}/g, "x").replace(/\\./g, "x").length;
  }
}

const argv = process.argv.slice(2);
const optOf = (n) => { const i = argv.indexOf(n); return i >= 0 && i + 1 < argv.length ? argv[i + 1] : null; };
const afterArg = optOf("--after");
const afterFile = afterArg ? afterArg.replace(/:\d+$/, "") : null;
const after = afterArg ? Number(afterArg.slice(afterFile.length + 1)) : null;
const only = (optOf("--rows") || "").split(",").filter(Boolean);

/* Row declarations, anywhere in the file: { "name", <pred>, "KEY", SESS_… }. The KEY is the third field. */
const placed = [], unplaced = [];
for (const m of rowFiles.map((f) => f.lines.join("\n")).join("\n").matchAll(/\{\s*"([a-z][a-z0-9-]*)"\s*,\s*[^,]+,\s*"([^"]*)"\s*,\s*SESS_/g)) {
  const [, name, key] = m;
  if (only.length && !only.includes(name)) continue;
  let hit = null;
  for (const d of docs) {
    for (let i = d.open; i <= d.close; i++)
      if (key && d.lines[i].includes(key)) { hit = { doc: d.name, line: i + 1, off: d.off.get(i + 1) ?? -1 }; break; }
    if (hit) break;                            /* FIRST document that mentions it — a key may occur in several */
  }
  (hit ? placed : unplaced).push({ name, key, ...(hit || {}) });
}
placed.sort((a, b) => (a.doc === b.doc ? a.line - b.line : a.doc.localeCompare(b.doc)));

for (const d of docs)
  console.log(`${d.name}: ${d.file} lines ${d.open + 1}..${d.close + 1}, ${d.total} characters, ` +
              `${placed.filter((r) => r.doc === d.name).length} row(s) placed here`);
console.log(`${placed.length} row(s) placed by KEY across ${docs.length} document(s), ${unplaced.length} unplaced`);
if (after !== null) {
  /* A SOURCE LINE BELONGS TO ONE DOCUMENT, so a split is reported against that one and the others are stated
     as untouched rather than silently counted on either side. */
  const owner = docs.find((d) => d.file.endsWith(afterFile) && after > d.open + 1 && after <= d.close + 1);
  if (!owner) console.log(`${afterArg} is in none of the page literals — no split made`);
  else {
    const mine = placed.filter((r) => r.doc === owner.name);
    const before = mine.filter((r) => r.line < after), at = mine.filter((r) => r.line >= after);
    console.log(`split at source line ${after}, which is inside ${owner.name}: ${before.length} before, ` +
                `${at.length} at or after, and ${placed.length - mine.length} row(s) in the other ` +
                `document(s) are on NEITHER side of it`);
    const cut = owner.off.get(after);
    if (cut !== undefined) console.log(`  that line begins at character ${cut} of ${owner.name}'s ${owner.total} ` +
                                       `(${((cut / owner.total) * 100).toFixed(1)}% through THAT document, ` +
                                       `which is not a fraction of the fixture)`);
  }
}
for (const r of placed) {
  if (after !== null && r.line < after) continue;
  console.log(`  ${r.doc.padEnd(13)} ${String(r.line).padStart(5)}  ${String(r.off).padStart(7)}  ` +
              `${r.name.padEnd(24)} ${r.key}`);
}
if (unplaced.length)
  console.log(`\nUNPLACED (no fixture line contains the KEY) — these are not "late", they are UNLOCATED, and a ` +
              `reach reading says nothing about them: ${unplaced.map((r) => r.name).join(", ")}`);
