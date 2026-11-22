/* Picks the native fixture documents a commit range runs, by the reach the documents were observed to have.
 *
 *   node engine/fixturepick.mjs fold --table <reach-table.json> --rows <dir> --out <map.json>
 *   node engine/fixturepick.mjs <from>..<to> --map <map.json> --sample <n> [--seed <s>] [--json]
 *
 * `fold` reads a sweep's row files (<doc>.reach, written by `node engine/build.mjs native reach`'s program run
 * as `APICLIENT_REACH_FILE=<dir>/<doc>.reach qjs-native-reach --doc <doc>`) into one map: per document, the
 * functions its process entered and the functions inlined into those (engine/reach_table.mjs).
 *
 * The pick prints every document of test_forced.c's TF_DOCS at <to> in one of three tiers:
 *   named   the range names it: a commit message says `--doc <name>` or "the <name> document", or a diff line
 *           lies in its source array (engine/host/fixture/*.h) or its TF_DOCS entry;
 *   reach   its mapped reach holds a function the range changed;
 *   sample  drawn from the rest with the seed (printed, and drawn when none is given).
 * A changed function is the definition enclosing a changed code line, on the side of the diff the line is on.
 * A changed `#define` or function declaration outside every function changes the functions that use its name
 * (closed over the macros that use it) in its file and, for a header, every file including it; any other
 * top-level line changes every function of those files. Changed functions the map's table does not hold are
 * listed as unobserved, and ones it holds that no mapped document entered as unreached: neither selects
 * anything, and both are shown.
 *
 * Named residual: a changed type or variable declaration selects every function of its file and its
 * includers. Not covered: narrowing to the functions that name the type or a variable declared with it; the
 * next diff closes the identifier set over declarations as it is closed over macros. Its absence shows as a
 * range that changes one struct and whose changed list holds its whole file.
 * Named residual: engine/lexbor's own sources are compiled by its cmake build without the reach flags, so a
 * lexbor function outside a host header is unobserved. Not covered: instrumenting the lexbor archive; the next
 * diff passes the coverage flags through lexborNativeArchive. Its absence shows as lexbor definitions listed
 * unobserved for a range that changed them. */

import { execFileSync } from "node:child_process";
import { randomInt } from "node:crypto";
import { readdirSync, readFileSync, writeFileSync } from "node:fs";
import { basename, dirname, join, posix } from "node:path";
import { fileURLToPath } from "node:url";
import { readReachRow, readReachTable } from "./reach_table.mjs";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "..");
const MAP_FORMAT = "apiclient-reach-map/1";
const DOC_TABLE = "engine/host/test_forced.c";
const FIXTURE_DIR = "engine/host/fixture/";
/* The program's C: the directories engine/build.mjs compiles from (its STAMP_CONE). */
const PROGRAM_DIRS = ["engine/host/", "engine/qjs/", "engine/lexbor/"];

const git = (...args) => execFileSync("git", args, { cwd: ROOT, encoding: "utf8", maxBuffer: 1 << 30 });
const showAt = (rev, path) => {
  try { return git("show", `${rev}:${path}`); } catch { return null; }
};

/* ── The map ─────────────────────────────────────────────────────────────────────────────────────────────── */

const pack = (set, n) => {
  const b = Buffer.alloc(Math.ceil(n / 8));
  for (const i of set) b[i >> 3] |= 1 << (i & 7);
  return b.toString("base64");
};
const unpack = (s) => {
  const b = Buffer.from(s, "base64"), out = new Set();
  for (let i = 0; i < b.length * 8; i++) if (b[i >> 3] & (1 << (i & 7))) out.add(i);
  return out;
};

function fold(tablePath, rowDir, outPath) {
  const table = readReachTable(tablePath);
  const docs = {};
  for (const f of readdirSync(rowDir).filter((f) => f.endsWith(".reach")).sort()) {
    const flags = readReachRow(join(rowDir, f), table);
    const entered = new Set(), inlined = new Set();
    flags.forEach((v, g) => {
      if (!v) return;
      entered.add(table.own[g]);
      for (const i of table.inlined[g]) inlined.add(i);
    });
    for (const i of entered) inlined.delete(i);
    docs[basename(f, ".reach")] = { entered: pack(entered, table.functions.length),
                                    inlined: pack(inlined, table.functions.length),
                                    flags: flags.reduce((n, v) => n + (v ? 1 : 0), 0) };
  }
  if (!Object.keys(docs).length) throw new Error(`[fixturepick] ${rowDir} holds no <doc>.reach row file`);
  writeFileSync(outPath, JSON.stringify({ format: MAP_FORMAT, buildId: table.buildId, head: table.head, dirty: table.dirty,
                                          guards: table.guards, functions: table.functions, docs }));
  console.log(`[fixturepick] map -> ${outPath}: ${Object.keys(docs).length} document(s) over ` +
              `${table.functions.length} functions (${table.guards} flags), build ${table.buildId}, head ${table.head}`);
}

function readMap(path) {
  const m = JSON.parse(readFileSync(path, "utf8"));
  if (m.format !== MAP_FORMAT) throw new Error(`[fixturepick] ${path} is not a ${MAP_FORMAT} map`);
  return m;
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
function docTable(text) {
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
  const map = readMap(opts.map);
  const index = new Map(map.functions.map(([f, n], i) => [f + "\0" + n, i]));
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
  const outside = [];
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
    for (const [f, n] of map.functions) if (f === file) mark(f + "\0" + n, 2, why);
    const sc = scanAt(to, file);
    if (sc) for (const fn of sc.fns) mark(file + "\0" + fn.name, 2, why);
  };
  /* The functions of `files` (at <to>) whose bodies use one of `idents`, closed over the macros of those files
     whose bodies use one, and every definition of an ident the map holds. */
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
    for (const [f, n] of map.functions) if (idents.includes(n)) mark(f + "\0" + n, 1, why);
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
      if (path.startsWith(FIXTURE_DIR)) {
        const arrays = docArrays(sc.text);
        top = live.filter((l) => {
          const a = arrays.find((x) => l >= x.start && l <= x.end);
          if (a) for (const n of byMacro.get(a.macro) || []) nameDoc(n, `its source ${a.macro} changed (${path})`);
          return !a;
        });
        if (top.length) for (const a of arrays) for (const n of byMacro.get(a.macro) || [])
          nameDoc(n, `its fixture header ${path} changed outside its source`);
      }
      const scope = path.endsWith(".h") ? [path, ...includedBy(path)] : [path];
      for (const l of top) {
        const f = sc.fns.find((x) => l >= x.start && l <= x.end);
        if (f) { mark(path + "\0" + f.name, 0, `${side} line ${l}`); continue; }
        /* A changed macro or function declaration reaches what uses its name; any other top-level line (a
           type, a variable, an include) reaches every function of its file and of the files including it. */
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
  const docBits = Object.entries(map.docs).map(([d, r]) => [d, unpack(r.entered), unpack(r.inlined)]);
  for (const [key, { why }] of [...changed].sort((a, b) => a[1].rank - b[1].rank || (a[0] < b[0] ? -1 : 1))) {
    const i = index.get(key);
    const [file, fname] = key.split("\0");
    if (i === undefined) { unobserved.push({ file, name: fname, why }); continue; }
    let hit = 0;
    for (const [d, entered, inlined] of docBits) {
      const how = entered.has(i) ? "entered" : inlined.has(i) ? "inlined into an entered function" : null;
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
  const unmapped = docsAt.map((d) => d.name).filter((n) => !(n in map.docs));
  const changedReport = [...changed].map(([key, { why }]) => {
    const [file, name] = key.split("\0"), i = index.get(key);
    const docs = i === undefined ? null : docBits.filter(([, e]) => e.has(i)).length;
    const inl = i === undefined ? null : docBits.filter(([, e, n]) => !e.has(i) && n.has(i)).length;
    return { file, name, why, entered: docs, inlined: inl };
  }).sort((a, b) => (a.file + a.name).localeCompare(b.file + b.name));
  return { from, to, seed, map: { buildId: map.buildId, head: map.head, docs: Object.keys(map.docs).length },
           picked: docsAt.filter((d) => tier.has(d.name)).map((d) => ({ doc: d.name, ...tier.get(d.name) })),
           changed: changedReport, unobserved, unreached, unmapped, outside };
}

function printPick(r) {
  const count = (t) => r.picked.filter((p) => p.tier === t).length;
  console.log(`fixturepick ${r.from.slice(0, 9)}..${r.to.slice(0, 9)}  seed ${r.seed}  map build ${r.map.buildId} ` +
              `(head ${r.map.head}, ${r.map.docs} documents)`);
  console.log(`picked ${r.picked.length}: ${count("named")} named, ${count("reach")} reach, ${count("sample")} sample`);
  for (const p of r.picked) console.log(`${p.tier}\t${p.doc}\t${p.why}`);
  for (const c of r.changed)
    console.log(`changed\t${c.file}:${c.name}\t` + (c.entered === null ? "not in the map's table" :
                `entered by ${c.entered}, inlined into an entered function in ${c.inlined} more`) + `\t(${c.why})`);
  for (const u of r.unobserved) console.log(`unobserved\t${u.file}:${u.name}\t(${u.why})`);
  for (const u of r.unreached) console.log(`unreached\t${u.file}:${u.name}\t(${u.why})`);
  if (r.unmapped.length) console.log(`unmapped\t${r.unmapped.length} document(s) with no row in the map: ${r.unmapped.join(" ")}`);
  for (const f of r.outside) console.log(`outside\t${f}\tchanged, and no C source of the program`);
  console.log(`docs ${r.picked.map((p) => p.doc).join(" ")}`);
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const argv = process.argv.slice(2);
  const val = (k) => { const i = argv.indexOf(k); return i < 0 ? undefined : argv[i + 1]; };
  if (argv[0] === "fold") {
    const [t, rows, out] = [val("--table"), val("--rows"), val("--out")];
    if (!t || !rows || !out) throw new Error("usage: node engine/fixturepick.mjs fold --table <t> --rows <dir> --out <map>");
    fold(t, rows, out);
  } else {
    const mapPath = val("--map"), sample = val("--sample"), seed = val("--seed");
    if (!argv[0] || !mapPath || sample === undefined || !/^\d+$/.test(sample) || (seed !== undefined && !/^\d+$/.test(seed)))
      throw new Error("usage: node engine/fixturepick.mjs <from>..<to> --map <map.json> --sample <n> [--seed <s>] [--json]");
    const r = pick(argv[0], { map: mapPath, sample: +sample, seed: seed === undefined ? undefined : +seed });
    if (argv.includes("--json")) console.log(JSON.stringify(r, null, 1));
    else printPick(r);
  }
}
