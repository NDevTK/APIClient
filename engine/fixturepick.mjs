/* Picks the native fixture documents a commit range runs, by the reach each document was last observed to have.
 *   node engine/fixturepick.mjs <from>..<to> [--store <reach store>] --sample <n> [--seed <s>] [--json]
 * The reach store (engine/reach_table.mjs; --store, else APICLIENT_REACH_STORE) holds the rows every exploring
 * --doc run of a reach program (`node engine/build.mjs native reach`) writes. Each document's newest row is read
 * through its own program's table, so rows of many revisions combine by function identity, and each row's
 * revision and its distance from <to> are printed beside what it selects, so a stale row is visible. No sweep is
 * needed: the reach program's runs that happen anyway keep the rows fresh.
 * The pick puts each TF_DOCS document at <to> in a tier: named (a message or a diff line names it), reach (its
 * newest row holds a function the range changed), or sample (drawn from the rest with the printed seed, drawn
 * when none is given). Changed functions no newest row's table holds are listed unobserved, and ones no document's
 * newest row entered unreached; neither selects anything. */

import { execFileSync } from "node:child_process";
import { randomInt } from "node:crypto";
import { dirname, join, posix } from "node:path";
import { fileURLToPath } from "node:url";
import { newestReachRows, readReachRow, storedReachTable } from "./reach_table.mjs";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "..");
const DOC_TABLE = "engine/host/test_forced.c";
const FIXTURE_DIR = "engine/host/fixture/";
/* The program's C: the directories engine/build.mjs compiles from (its STAMP_CONE). */
const PROGRAM_DIRS = ["engine/host/", "engine/qjs/", "engine/lexbor/"];

const git = (...args) => execFileSync("git", args, { cwd: ROOT, encoding: "utf8", maxBuffer: 1 << 30 });
const showAt = (rev, path) => {
  try { return git("show", `${rev}:${path}`); } catch { return null; }
};

/* ── The rows ───────────────────────────────────────────────────────────────────────────────────────────── */

/* How far the revision `head` is from `to`: commits it has that `to` lacks (ahead) and commits of `to` it lacks
   (behind), or unknown for a revision this repository does not hold. */
function distance(head, to) {
  if (head === to) return { ahead: 0, behind: 0 };
  try { git("cat-file", "-e", head + "^{commit}"); } catch { return { unknown: true }; }
  const [ahead, behind] = git("rev-list", "--left-right", "--count", `${head}...${to}`).trim().split(/\s+/).map(Number);
  return { ahead, behind };
}

/* Each document's newest row in the reach store `store`, as doc -> { flags, set, table, buildId, head, dirty,
   ahead, behind }, and per program table the flags that enter each function identity ("file\0name") and the flags
   whose function it was inlined into. A function shared by several programs is one identity, so rows of different
   builds answer one question. */
function storeReach(store, to) {
  const tables = new Map(), docs = new Map();
  for (const [doc, row] of newestReachRows(store)) {
    if (!tables.has(row.buildId)) {
      const t = storedReachTable(store, row.buildId), own = new Map(), inl = new Map();
      const key = (i) => t.functions[i][0] + "\0" + t.functions[i][1];
      const add = (m, k, g) => { if (!m.has(k)) m.set(k, []); m.get(k).push(g); };
      for (let g = 0; g < t.guards; g++) {
        add(own, key(t.own[g]), g);
        for (const i of t.inlined[g]) add(inl, key(i), g);
      }
      tables.set(row.buildId, { t, own, inl, distance: distance(t.head, to) });
    }
    const tab = tables.get(row.buildId), flags = readReachRow(row.path, tab.t);
    docs.set(doc, { flags, set: flags.reduce((n, v) => n + (v ? 1 : 0), 0), table: tab, buildId: row.buildId,
                    head: tab.t.head, dirty: tab.t.dirty.length, ...tab.distance });
  }
  if (!docs.size) throw new Error(`[fixturepick] the reach store ${store} holds no row`);
  return { docs, tables };
}

/* How the newest row `r` reached the function identity `key`: entered, inlined into an entered function, or null. */
function reachOf(r, key) {
  const any = (gs) => gs !== undefined && gs.some((g) => r.flags[g]);
  return any(r.table.own.get(key)) ? "entered" : any(r.table.inl.get(key)) ? "inlined into an entered function" : null;
}

/* ── C structure ─────────────────────────────────────────────────────────────────────────────────────────── */

/* The text with comments, string and character literals and preprocessor lines blanked (newlines kept), per
   line whether it holds anything but comments and space (a literal or a directive is code), and each
   `#define` as { name, start, end, body } with the body's comments removed. */
export function cMask(text) {
  const out = text.split("");
  const n = text.length;
  const code = new Set(), macros = [];
  let line = 1, lineStart = true;
  const blank = (i) => { if (out[i] !== "\n") out[i] = " "; };
  for (let i = 0; i < n; i++) {
    const c = text[i];
    if (c === "\n") { line++; lineStart = true; continue; }
    if (c === "/" && text[i + 1] === "*") {
      const end = text.indexOf("*/", i + 2);
      const stop = end < 0 ? n : end + 2;
      for (; i < stop; i++) { if (text[i] === "\n") line++; blank(i); }
      i--;
      continue;
    }
    if (c === "/" && text[i + 1] === "/") {
      for (; i < n && text[i] !== "\n"; i++) blank(i);
      i--;
      continue;
    }
    if (c === " " || c === "\t" || c === "\r" || c === "\f") continue;
    code.add(line);
    if (lineStart && c === "#") {
      /* A directive runs to an unescaped newline; a block comment inside it may span lines. */
      const start = line;
      let body = "";
      for (; i < n && !(text[i] === "\n" && text[i - 1] !== "\\"); i++) {
        if (text[i] === "/" && text[i + 1] === "*") {
          const end = text.indexOf("*/", i + 2);
          const stop = end < 0 ? n : end + 2;
          for (; i < stop; i++) { if (text[i] === "\n") line++; blank(i); }
          i--;
          body += " ";
          continue;
        }
        if (text[i] === "\n") { line++; code.add(line); }
        body += text[i];
        blank(i);
      }
      const d = /^#\s*define\s+([A-Za-z_][A-Za-z0-9_]*)/.exec(body);
      if (d) macros.push({ name: d[1], start, end: line, body });
      i--;
      lineStart = false;
      continue;
    }
    lineStart = false;
    if (c === '"' || c === "'") {
      blank(i);
      for (i++; i < n && text[i] !== c; i++) {
        if (text[i] === "\\") { blank(i); i++; }
        if (text[i] === "\n") { line++; code.add(line); }
        blank(i);
      }
      blank(i);
    }
  }
  return { masked: out.join(""), code, macros };
}

const ATTRIBUTE_CALLS = new Set(["__attribute__", "__declspec", "__asm__", "asm", "__asm"]);

/* Every top-level function definition as { name, start, end } (1-based lines, inclusive) in `fns`, and every
   top-level declaration ending in `;` as { name, start, end } in `decls` (name null unless it declares a
   function), read off the masked text: a top-level `{` whose declaration holds a parenthesised group and no
   `=` begins a definition, and the name is the identifier before its last group that is not an attribute (a
   leading attribute macro such as check.h's APICLIENT_PRINTF is a group too). An `extern "C" {` block is
   transparent. Refuses unbalanced braces. */
export function cFunctions(text, label) {
  const { masked } = cMask(text);
  const fns = [], decls = [];
  let depth = 0, declStart = 0, open = -1, isFn = false, name = null, line = 1, openLine = 0, linkage = 0;
  const lineAt = [];
  for (let i = 0; i < masked.length; i++) {
    lineAt[i] = line;
    const c = masked[i];
    if (c === "\n") line++;
    if (c === "{") {
      if (depth === 0 && /^\s*extern\s*$/.test(masked.slice(declStart, i))) {
        linkage++;
        declStart = i + 1;
        continue;
      }
      if (depth === 0) {
        const decl = masked.slice(declStart, i);
        open = i;
        openLine = line;
        name = functionName(decl);
        isFn = name !== null;
      }
      depth++;
    } else if (c === "}" && depth === 0 && linkage > 0) {
      linkage--;
      declStart = i + 1;
    } else if (c === "}") {
      depth--;
      if (depth < 0) throw new Error(`[fixturepick] ${label}: a } at line ${line} closes no block`);
      if (depth === 0) {
        if (isFn) {
          const lead = masked.slice(declStart, open).search(/\S/);
          fns.push({ name, start: lineAt[declStart + lead] ?? openLine, end: line });
        }
        declStart = i + 1;
        isFn = false;
      }
    } else if (c === ";" && depth === 0) {
      const decl = masked.slice(declStart, i), lead = decl.search(/\S/);
      if (lead >= 0) decls.push({ name: functionName(decl), start: lineAt[declStart + lead], end: line });
      declStart = i + 1;
    }
  }
  if (depth !== 0) throw new Error(`[fixturepick] ${label}: ${depth} block(s) are open at the end of the file`);
  return { fns, decls, masked };
}

const C_KEYWORDS = new Set(["void", "char", "short", "int", "long", "float", "double", "signed", "unsigned",
  "_Bool", "bool", "const", "volatile", "static", "extern", "inline", "return", "if", "while", "for", "switch",
  "sizeof", "typedef", "struct", "union", "enum", "_Static_assert", "static_assert", "_Alignas", "typeof"]);

function functionName(decl) {
  if (/=/.test(decl.replace(/\([^()]*\)/g, ""))) return null;
  if (/\b(struct|union|enum)\b[^()]*$/.test(decl)) return null;
  let depth = 0, name = null;
  for (let i = 0; i < decl.length; i++) {
    if (decl[i] === "(") {
      if (depth === 0) {
        const m = /([A-Za-z_][A-Za-z0-9_]*)\s*\($/.exec(decl.slice(0, i + 1));
        if (m && !ATTRIBUTE_CALLS.has(m[1])) name = C_KEYWORDS.has(m[1]) ? null : m[1];
      }
      depth++;
    } else if (decl[i] === ")") depth--;
  }
  return name;
}

/* Each `static const char HTML_X[] =` array of a fixture header as { macro, start, end }. */
function docArrays(text) {
  const { masked } = cMask(text);
  const out = [];
  const lines = masked.split("\n");
  const raw = text.split("\n");
  for (let l = 0; l < raw.length; l++) {
    const m = /^static const char (HTML_\w+)\[\]\s*=/.exec(raw[l]);
    if (!m) continue;
    let e = l;
    while (e < lines.length && !/;/.test(lines[e])) e++;
    out.push({ macro: m[1], start: l + 1, end: e + 1 });
  }
  return out;
}

/* TF_DOCS's entries as { name, macro, line }. */
export function docTable(text) {
  const lines = text.split("\n");
  const open = lines.findIndex((l) => /^TF_DOCS\[\] = \{/.test(l));
  if (open < 0) throw new Error(`[fixturepick] ${DOC_TABLE} declares no TF_DOCS table`);
  const out = [];
  for (let l = open + 1; l < lines.length && !/^\};/.test(lines[l]); l++) {
    const m = /^\s*\{\s*"([a-z0-9-]+)",\s*(HTML_\w+)/.exec(lines[l]);
    if (m) out.push({ name: m[1], macro: m[2], line: l + 1 });
  }
  if (!out.length) throw new Error(`[fixturepick] ${DOC_TABLE}'s TF_DOCS table holds no entry this reader parses`);
  return out;
}

/* ── The range ───────────────────────────────────────────────────────────────────────────────────────────── */

/* Each changed path with the lines its old side removed and its new side added (git diff -U0, no renames). */
function changedLines(from, to) {
  const out = new Map();
  let cur = null;
  for (const line of git("diff", "-U0", "--no-color", "--no-renames", from, to).split("\n")) {
    let m;
    if ((m = /^diff --git a\/(.*) b\/(.*)$/.exec(line))) {
      cur = { path: m[2], old: [], new: [] };
      out.set(m[2], cur);
    } else if (cur && (m = /^@@ -(\d+)(?:,(\d+))? \+(\d+)(?:,(\d+))? @@/.exec(line))) {
      const [os, oc, ns, nc] = [+m[1], m[2] === undefined ? 1 : +m[2], +m[3], m[4] === undefined ? 1 : +m[4]];
      for (let i = 0; i < oc; i++) cur.old.push(os + i);
      for (let i = 0; i < nc; i++) cur.new.push(ns + i);
    }
  }
  return out;
}

/* Every program header's includers, at `rev`: `#include "x"` resolved against the including file's
   directory, then the include roots engine/build.mjs states (`--list-include-roots`). */
function includers(rev) {
  const roots = JSON.parse(execFileSync(process.execPath, [join(ROOT, "engine", "build.mjs"), "--list-include-roots"],
                                        { cwd: ROOT, encoding: "utf8" }))[0].roots;
  const files = new Set(git("ls-tree", "-r", "--name-only", rev, "--", ...PROGRAM_DIRS).split("\n").filter(Boolean));
  const by = new Map();
  let grep = "";
  try { grep = git("grep", "-E", "^[[:space:]]*#[[:space:]]*include[[:space:]]*\"", rev, "--", ...PROGRAM_DIRS); }
  catch (e) { if (e.status !== 1) throw e; }
  for (const line of grep.split("\n")) {
    const m = /^[^:]+:([^:]+):\s*#\s*include\s*"([^"]+)"/.exec(line);
    if (!m) continue;
    const cands = [posix.normalize(posix.join(posix.dirname(m[1]), m[2])), ...roots.map((r) => posix.join(r, m[2]))];
    const hit = cands.find((c) => files.has(c));
    if (hit === undefined) continue;
    if (!by.has(hit)) by.set(hit, new Set());
    by.get(hit).add(m[1]);
  }
  return (header) => {
    const seen = new Set(), work = [header];
    while (work.length) for (const f of by.get(work.pop()) || []) if (!seen.has(f)) { seen.add(f); work.push(f); }
    return seen;
  };
}

/* The documents the range's messages name. Heuristic: the two spellings of a document in this project's
   commit messages, `--doc <name>` and "the <name> document"; in the 2000 messages before 295b84291 the first
   occurs 187 times and the second names a TF_DOCS member 85 times, while a bare or backticked member name is
   most often a function, a concept or an English word. */
function namedByMessages(messages, names) {
  const out = new Map();
  for (const m of messages.matchAll(/--doc[ =]([a-z0-9-]+)|\bthe ([a-z0-9-]+) (?:document|doc)\b/gi)) {
    const n = (m[1] || m[2]).toLowerCase();
    if (names.has(n) && !out.has(n)) out.set(n, `the messages name it (${m[0]})`);
  }
  return out;
}

function mulberry32(seed) {
  let a = seed >>> 0;
  return () => {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = a;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

function pick(range, opts) {
  const m = /^(.+?)\.\.(.+)$/.exec(range);
  if (!m) throw new Error(`[fixturepick] the range ${JSON.stringify(range)} is not <from>..<to>`);
  const [from, to] = [git("rev-parse", "--verify", m[1] + "^{commit}").trim(), git("rev-parse", "--verify", m[2] + "^{commit}").trim()];
  const store = storeReach(opts.store, to);
  /* Every function identity a newest row's table holds, as [file, name]. */
  const known = new Map();
  for (const { t } of store.tables.values()) for (const [f, n] of t.functions) known.set(f + "\0" + n, [f, n]);
  const docsAt = docTable(showAt(to, DOC_TABLE));
  const names = new Set(docsAt.map((d) => d.name));
  const byMacro = new Map();
  for (const d of [...docTable(showAt(from, DOC_TABLE) ?? showAt(to, DOC_TABLE)), ...docsAt])
    if (names.has(d.name)) {
      if (!byMacro.has(d.macro)) byMacro.set(d.macro, new Set());
      byMacro.get(d.macro).add(d.name);
    }

  const named = namedByMessages(git("log", "--format=%B", `${from}..${to}`), names);
  const nameDoc = (n, why) => { if (names.has(n) && !named.has(n)) named.set(n, why); };
  /* "file\0name" -> { rank, why }: a changed body (0) outranks a use of a changed declaration or macro (1),
     which outranks a file-wide change (2), so each function keeps the strongest reason that selected it. */
  const changed = new Map();
  const mark = (key, rank, why) => {
    const had = changed.get(key);
    if (had === undefined || rank < had.rank) changed.set(key, { rank, why });
  };
  const outside = [], unnamed = new Set();
  /* The documents fixture/<base>.c (their rows) and fixture/<base>.h are the files of: the TF_DOCS member named
     <base>, and every member whose source array the header defines at either end of the range. A row keyed on
     a statement another document also makes runs for that one too, and only the sample tier can draw it. */
  const fixtureFamily = (path) => {
    const base = path.slice(FIXTURE_DIR.length).replace(/\.[ch]$/, ""), out = new Set(names.has(base) ? [base] : []);
    for (const rev of [from, to]) {
      const h = scanAt(rev, FIXTURE_DIR + base + ".h");
      if (h !== null) for (const a of docArrays(h.text)) for (const n of byMacro.get(a.macro) || []) out.add(n);
    }
    return out;
  };
  const includedBy = includers(to);
  const scans = new Map();
  const scanAt = (rev, path) => {
    const k = rev + ":" + path;
    if (!scans.has(k)) {
      const text = showAt(rev, path);
      scans.set(k, text === null ? null : { text, ...cMask(text), ...cFunctions(text, `${path} at ${rev.slice(0, 9)}`) });
    }
    return scans.get(k);
  };
  const fileWide = (file, why) => {
    for (const [k, [f]] of known) if (f === file) mark(k, 2, why);
    const sc = scanAt(to, file);
    if (sc) for (const fn of sc.fns) mark(file + "\0" + fn.name, 2, why);
  };
  /* The functions of `files` (at <to>) whose bodies use one of `idents`, closed over the macros of those files
     whose bodies use one, and every definition of an ident a table holds. */
  const users = (idents, files, why) => {
    const want = new Set(idents);
    for (let grew = true; grew;) {
      grew = false;
      for (const f of files) for (const m of scanAt(to, f)?.macros || [])
        if (!want.has(m.name) && [...want].some((w) => new RegExp(`\\b${w}\\b`).test(m.body.slice(m.body.indexOf(m.name) + m.name.length)))) {
          want.add(m.name);
          grew = true;
        }
    }
    const re = new RegExp(`\\b(?:${[...want].join("|")})\\b`);
    for (const f of files) {
      const sc = scanAt(to, f);
      if (!sc) continue;
      const lines = sc.masked.split("\n");
      for (const fn of sc.fns)
        if (re.test(lines.slice(fn.start - 1, fn.end).join("\n"))) mark(f + "\0" + fn.name, 1, why);
    }
    for (const [k, [, n]] of known) if (idents.includes(n)) mark(k, 1, why);
  };
  for (const [path, ch] of changedLines(from, to)) {
    if (!PROGRAM_DIRS.some((d) => path.startsWith(d)) || !/\.[ch]$/.test(path)) { outside.push(path); continue; }
    for (const [side, rev, lines] of [["old", from, ch.old], ["new", to, ch.new]]) {
      if (!lines.length) continue;
      const sc = scanAt(rev, path);
      if (sc === null) continue;
      const live = lines.filter((l) => sc.code.has(l));
      if (!live.length) continue;
      if (path === DOC_TABLE && side === "new")
        for (const d of docsAt) if (live.includes(d.line)) nameDoc(d.name, `its TF_DOCS entry changed`);
      let top = live;
      /* A document's rows file names its documents and selects nothing by reach: every rows function runs in
         every document's first probe pass, so each row holds all of them. */
      if (path.startsWith(FIXTURE_DIR) && path.endsWith(".c")) {
        const family = fixtureFamily(path);
        for (const n of family) nameDoc(n, `its rows file ${path} changed (${side} line ${live[0]})`);
        if (!family.size) unnamed.add(path);
        continue;
      }
      /* A fixture header holds documents' source arrays: a line inside one names that array's documents, and
         a line outside them names every document of the header's family and is a top-level line as well, since
         its macros also reach test_forced.c. */
      if (path.startsWith(FIXTURE_DIR)) {
        const arrays = docArrays(sc.text);
        top = live.filter((l) => {
          const a = arrays.find((x) => l >= x.start && l <= x.end);
          if (a) for (const n of byMacro.get(a.macro) || []) nameDoc(n, `its source ${a.macro} changed (${path})`);
          return !a;
        });
        if (top.length) for (const n of fixtureFamily(path))
          nameDoc(n, `its fixture header ${path} changed outside its source`);
      }
      const scope = path.endsWith(".h") ? [path, ...includedBy(path)] : [path];
      for (const l of top) {
        const f = sc.fns.find((x) => l >= x.start && l <= x.end);
        if (f) { mark(path + "\0" + f.name, 0, `${side} line ${l}`); continue; }
        /* A changed line inside a function changes it, on the line's side of the diff. A changed macro or
           function declaration reaches what uses its name; any other top-level line (a type, a variable, an
           include) reaches every function of its file and of the files including it.
           Named residual: not covered is narrowing a type or variable change to the functions naming the type
           or a variable declared with it; the next diff closes the identifier set over declarations as
           `users` closes it over macros. Its absence shows as a range changing one struct whose changed list
           holds its whole file. */
        const m = sc.macros.find((x) => l >= x.start && l <= x.end);
        const d = m ? null : sc.decls.find((x) => l >= x.start && l <= x.end);
        if (m) { users([m.name], scope, `uses ${m.name}, changed at ${path}:${l} (${side})`); continue; }
        if (d && d.name !== null && !/^\s*typedef\b/.test(sc.masked.split("\n").slice(d.start - 1, d.end).join(" "))) {
          users([d.name], scope, `uses ${d.name}, declared at ${path}:${l} (${side})`);
          continue;
        }
        for (const inc of scope) fileWide(inc, `top-level ${side} line ${l} of ${path}` + (inc === path ? "" : `, included by ${inc}`));
      }
    }
  }

  const reached = new Map();    /* doc -> { fn, how } */
  const unobserved = [], unreached = [];
  for (const [key, { why }] of [...changed].sort((a, b) => a[1].rank - b[1].rank || (a[0] < b[0] ? -1 : 1))) {
    const [file, fname] = key.split("\0");
    if (!known.has(key)) { unobserved.push({ file, name: fname, why }); continue; }
    let hit = 0;
    for (const [d, r] of store.docs) {
      const how = reachOf(r, key);
      if (how === null) continue;
      hit++;
      if (!reached.has(d)) reached.set(d, { fn: `${file}:${fname}`, how });
    }
    if (!hit) unreached.push({ file, name: fname, why });
  }

  const seed = opts.seed ?? randomInt(0, 2 ** 31);
  const tier = new Map();
  for (const d of docsAt) {
    if (named.has(d.name)) tier.set(d.name, { tier: "named", why: named.get(d.name) });
    else if (reached.has(d.name)) {
      const r = reached.get(d.name);
      tier.set(d.name, { tier: "reach", why: `${r.how}: ${r.fn}` });
    }
  }
  const rest = docsAt.map((d) => d.name).filter((n) => !tier.has(n)).sort();
  const rnd = mulberry32(seed);
  for (let i = rest.length - 1; i > 0; i--) {
    const j = Math.floor(rnd() * (i + 1));
    [rest[i], rest[j]] = [rest[j], rest[i]];
  }
  for (const n of rest.slice(0, opts.sample)) tier.set(n, { tier: "sample", why: `seed ${seed}` });
  const unmapped = docsAt.map((d) => d.name).filter((n) => !store.docs.has(n));
  const changedReport = [...changed].map(([key, { why }]) => {
    const [file, name] = key.split("\0"), hows = [...store.docs.values()].map((r) => reachOf(r, key));
    return { file, name, why, entered: known.has(key) ? hows.filter((h) => h === "entered").length : null,
             inlined: known.has(key) ? hows.filter((h) => h !== null && h !== "entered").length : null };
  }).sort((a, b) => (a.file + a.name).localeCompare(b.file + b.name));
  /* Each newest row's program: its revision, that revision's distance from <to>, and the documents it answers. */
  const builds = [...store.tables].map(([buildId, { t, distance: dist }]) => ({
    buildId, head: t.head, dirty: t.dirty.length, ...dist,
    docs: [...store.docs].filter(([, r]) => r.buildId === buildId).map(([d]) => d).sort() }));
  const rowOf = (d) => {
    const r = store.docs.get(d);
    return r === undefined ? null : { buildId: r.buildId, head: r.head, dirty: r.dirty, flags: r.set,
                                      ...(r.unknown ? { unknown: true } : { ahead: r.ahead, behind: r.behind }) };
  };
  return { from, to, seed, store: opts.store, builds,
           picked: docsAt.filter((d) => tier.has(d.name))
                         .map((d) => ({ doc: d.name, ...tier.get(d.name), row: rowOf(d.name) })),
           changed: changedReport, unobserved, unreached, unmapped, outside, unnamed: [...unnamed].sort() };
}

/* A row's revision and its distance from <to>, as printed. */
const rowText = (r) => `${r.head.slice(0, 9)}` + (r.unknown ? " (not in this repository)"
  : r.ahead === 0 && r.behind === 0 ? " (at <to>)" : ` (${r.behind} behind, ${r.ahead} ahead of <to>)`) +
  (r.dirty ? `, ${r.dirty} dirty path(s)` : "");

function printPick(r) {
  const count = (t) => r.picked.filter((p) => p.tier === t).length;
  console.log(`fixturepick ${r.from.slice(0, 9)}..${r.to.slice(0, 9)}  seed ${r.seed}  store ${r.store}`);
  for (const b of r.builds)
    console.log(`rows\t${b.docs.length} document(s) from build ${b.buildId.slice(0, 12)} at ${rowText(b)}`);
  console.log(`picked ${r.picked.length}: ${count("named")} named, ${count("reach")} reach, ${count("sample")} sample`);
  for (const p of r.picked)
    console.log(`${p.tier}\t${p.doc}\t${p.why}` +
                (p.tier === "reach" ? `\t(row ${rowText(p.row)}, ${p.row.flags} flags)` : ""));
  for (const c of r.changed)
    console.log(`changed\t${c.file}:${c.name}\t` + (c.entered === null ? "in no newest row's table" :
                `entered by ${c.entered}, inlined into an entered function in ${c.inlined} more`) + `\t(${c.why})`);
  for (const u of r.unobserved) console.log(`unobserved\t${u.file}:${u.name}\t(${u.why})`);
  for (const u of r.unreached) console.log(`unreached\t${u.file}:${u.name}\t(${u.why})`);
  if (r.unmapped.length) console.log(`unmapped\t${r.unmapped.length} document(s) with no row: ${r.unmapped.join(" ")}`);
  for (const f of r.outside) console.log(`outside\t${f}\tchanged, and no C source of the program`);
  for (const f of r.unnamed) console.log(`unnamed\t${f}\ta rows file whose name and header name no document`);
  console.log(`docs ${r.picked.map((p) => p.doc).join(" ")}`);
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const argv = process.argv.slice(2);
  const val = (k) => { const i = argv.indexOf(k); return i < 0 ? undefined : argv[i + 1]; };
  const store = val("--store") ?? process.env.APICLIENT_REACH_STORE, sample = val("--sample"), seed = val("--seed");
  if (!argv[0] || !store || sample === undefined || !/^\d+$/.test(sample) || (seed !== undefined && !/^\d+$/.test(seed)))
    throw new Error("usage: node engine/fixturepick.mjs <from>..<to> [--store <reach store>] --sample <n> [--seed <s>] " +
                    "[--json]; the store is --store or APICLIENT_REACH_STORE");
  const r = pick(argv[0], { store, sample: +sample, seed: seed === undefined ? undefined : +seed });
  if (argv.includes("--json")) console.log(JSON.stringify(r, null, 1));
  else printPick(r);
}
