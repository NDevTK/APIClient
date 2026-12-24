/* Comment-size gate (CLAUDE.md "Comments").
 *
 * Refuses a diff that adds a comment block longer than LIMIT lines, or grows one that already is, and any added
 * comment line that cites a CLAUDE.md section by its section sign or emphasizes by a run of words in capital
 * letters. It judges only what the diff ADDS, so standing blocks are untouched
 * until someone edits them; editing one that is over the limit is allowed as long as the edit does not make it
 * longer, and moving one unchanged, within its file or into another file of the same diff, is not adding it.
 *
 *   node engine/commentgate.mjs [--base <rev>] [--head <rev>]
 *
 * Defaults: base origin/main, head the working tree. The diff is taken from the merge base of the two.
 * Exit 0 pass, 1 refused, 2 usage or git failure.
 */
import { execFileSync } from "node:child_process";
import { readFileSync, existsSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { parse as babelParse } from "@babel/parser";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "..");
const LIMIT = 15;
const SOURCE = /\.(c|h|rs|js|mjs)$/;
const EXCLUDED = [/^engine\/qjs\/test262\//, /(^|\/)node_modules\//, /^engine\/\.work\//];

function die(code, ...lines) { for (const l of lines) console.error(`[commentgate] ${l}`); process.exit(code); }
function git(args) {
  try { return execFileSync("git", args, { cwd: ROOT, encoding: "utf8", maxBuffer: 1 << 30 }); }
  catch (e) { die(2, `git ${args.join(" ")} failed: ${e.message.split("\n")[0]}`); }
}

const argv = process.argv.slice(2);
const opt = (name) => { const i = argv.indexOf(name); return i >= 0 ? argv[i + 1] : null; };
for (let i = 0; i < argv.length; i++) {
  if (argv[i] === "--base" || argv[i] === "--head") { i++; continue; }
  die(2, `unknown argument ${argv[i]}`, "usage: node engine/commentgate.mjs [--base <rev>] [--head <rev>]");
}
const base = opt("--base") || "origin/main";
const head = opt("--head");
/* The diff starts at the merge base, so it holds only what the head's own side added: against a base that is
   not an ancestor (a lane behind main), a two-dot diff reads the base's newer blocks as the head growing them. */
const forkPoint = git(["merge-base", base, head || "HEAD"]).trim();
const range = head ? [forkPoint, head] : [forkPoint];

/* C/C++ comments, skipping string and character literals. Consecutive `//` lines form one block. */
function cComments(src) {
  const out = [];
  let i = 0, line = 1, prevLineEnd = -2;
  const n = src.length;
  while (i < n) {
    const c = src[i];
    if (c === "\n") { line++; i++; continue; }
    if (c === '"' || c === "'") {
      const q = c; i++;
      while (i < n && src[i] !== q && src[i] !== "\n") { if (src[i] === "\\") i++; i++; }
      i++; continue;
    }
    if (c === "/" && src[i + 1] === "*") {
      const start = line, b = i; i += 2;
      while (i < n && !(src[i] === "*" && src[i + 1] === "/")) { if (src[i] === "\n") line++; i++; }
      i += 2;
      out.push({ start, end: line, text: src.slice(b, i) });
      continue;
    }
    if (c === "/" && src[i + 1] === "/") {
      const b = i;
      while (i < n && src[i] !== "\n") i++;
      const last = out[out.length - 1];
      if (last && last.line && prevLineEnd === line - 1) { last.end = line; last.text += "\n" + src.slice(b, i); }
      else out.push({ start: line, end: line, text: src.slice(b, i), line: true });
      prevLineEnd = line;
      continue;
    }
    i++;
  }
  return out;
}

/* Rust comments (The Rust Reference, chapters Comments and Tokens), skipping string, raw string and character
   literals and telling a lifetime from a character literal. Block comments nest; consecutive `//` lines, doc
   lines among them, form one block. */
function rustComments(src) {
  const out = [];
  let i = 0, line = 1, prevLineEnd = -2;
  const n = src.length;
  const ident = (c) => c !== undefined && /[A-Za-z0-9_]/.test(c);
  const skipTo = (end) => { for (; i < end; i++) if (src[i] === "\n") line++; };
  while (i < n) {
    const c = src[i];
    if (c === "\n") { line++; i++; continue; }
    const raw = /^(?:b|c)?r(#*)"/.exec(src.slice(i, i + 260));
    if (raw && !ident(src[i - 1])) {
      const close = '"' + raw[1];
      const e = src.indexOf(close, i + raw[0].length);
      skipTo(e < 0 ? n : e + close.length);
      continue;
    }
    if (c === '"') {
      let j = i + 1;
      while (j < n && src[j] !== '"') { if (src[j] === "\\") j++; j++; }
      skipTo(j + 1);
      continue;
    }
    if (c === "'") {
      /* A character literal is one character or one escape between quotes; anything else opens a lifetime. */
      const m = /^'(?:\\(?:u\{[0-9A-Fa-f_]+\}|x[0-9A-Fa-f]{2}|.)|[^\\'\n])'/u.exec(src.slice(i, i + 16));
      i += m ? m[0].length : 1;
      continue;
    }
    if (c === "/" && src[i + 1] === "*") {
      const start = line, b = i;
      let depth = 1;
      i += 2;
      while (i < n && depth > 0) {
        if (src[i] === "/" && src[i + 1] === "*") { depth++; i += 2; continue; }
        if (src[i] === "*" && src[i + 1] === "/") { depth--; i += 2; continue; }
        if (src[i] === "\n") line++;
        i++;
      }
      out.push({ start, end: line, text: src.slice(b, i) });
      continue;
    }
    if (c === "/" && src[i + 1] === "/") {
      const b = i;
      while (i < n && src[i] !== "\n") i++;
      const last = out[out.length - 1];
      if (last && last.line && prevLineEnd === line - 1) { last.end = line; last.text += "\n" + src.slice(b, i); }
      else out.push({ start: line, end: line, text: src.slice(b, i), line: true });
      prevLineEnd = line;
      continue;
    }
    i++;
  }
  return out;
}

/* JS comments from the real parser; adjacent `//` lines are merged the same way. */
function jsComments(src) {
  let ast;
  try {
    ast = babelParse(src, { sourceType: "unambiguous", errorRecovery: true, allowReturnOutsideFunction: true,
                            allowAwaitOutsideFunction: true, plugins: ["importAttributes"] });
  } catch (e) { return null; }
  const out = [];
  for (const c of ast.comments) {
    const start = c.loc.start.line, end = c.loc.end.line, isLine = c.type === "CommentLine";
    const last = out[out.length - 1];
    if (isLine && last && last.line && last.end === start - 1) { last.end = end; last.text += "\n//" + c.value; }
    else out.push({ start, end, text: (isLine ? "//" : "/*") + c.value, line: isLine });
  }
  return out;
}

/* Emphasis by capital letters: the first run in a comment line of RUN or more consecutive words written wholly
   in capitals, or null. A word is two or more letters, with inner hyphens or apostrophes; a lone A or I inside a
   run neither counts nor ends it. A token holding an underscore, a digit or a sigil is an identifier and ends the
   run, and a run whose words are all separated by a comma, bar or slash is a list of names, not prose. */
const RUN = 4;
function emphasisRun(line) {
  let run = [], joints = 0, listed = 0, sep = false;
  const verdict = () => (run.length >= RUN && listed < joints ? run.join(" ") : null);
  for (const tok of line.split(/\s+/)) {
    const word = tok.replace(/^[^A-Za-z0-9_$#%@&]+|[^A-Za-z0-9_$#%@&]+$/g, "");
    const lists = /[,|\/]$/.test(tok);
    if (/^[A-Z]{2,}(?:[-'’][A-Z]+)*$/.test(word)) {
      if (run.length) { joints++; if (sep) listed++; }
      run.push(word); sep = lists;
      continue;
    }
    if (run.length && (word === "" || word === "A" || word === "I")) { sep = sep || (word === "" && lists); continue; }
    const v = verdict();
    if (v) return v;
    run = []; joints = 0; listed = 0; sep = false;
  }
  return verdict();
}

/* Added new-side lines, and each hunk's deletion count keyed by its new-side position. */
function hunks(path) {
  const diff = git(["diff", "-U0", "--no-color", ...range, "--", path]);
  const added = new Set(), dels = [];
  let newLine = 0;
  for (const l of diff.split("\n")) {
    const m = /^@@ -\d+(?:,(\d+))? \+(\d+)(?:,(\d+))? @@/.exec(l);
    if (m) {
      const oldCount = m[1] === undefined ? 1 : Number(m[1]);
      newLine = Number(m[2]);
      if (oldCount) dels.push({ at: newLine, count: oldCount });
      continue;
    }
    if (l.startsWith("+") && !l.startsWith("+++")) added.add(newLine++);
  }
  return { added, dels };
}

const keep = (f) => f && SOURCE.test(f) && !EXCLUDED.some((r) => r.test(f));
const files = git(["diff", "--name-only", "--diff-filter=AMR", ...range]).split("\n").filter(keep);
/* In working-tree mode an untracked file is wholly added, and `git diff` does not list it. */
const untracked = head ? new Set() : new Set(git(["ls-files", "--others", "--exclude-standard"]).split("\n").filter(keep));
for (const f of untracked) files.push(f);

const commentsOf = (f, src) => (/\.(c|h)$/.test(f) ? cComments(src) : /\.rs$/.test(f) ? rustComments(src) : jsComments(src));
const baseOf = (f) => {
  try {
    return execFileSync("git", ["show", `${forkPoint}:${f}`],
                        { cwd: ROOT, encoding: "utf8", maxBuffer: 1 << 30, stdio: ["ignore", "pipe", "ignore"] });
  } catch (e) { return null; }   /* the file is new on this side */
};
const headOf = (f) => {
  if (!head) return existsSync(join(ROOT, f)) ? readFileSync(join(ROOT, f), "utf8") : null;
  try {
    return execFileSync("git", ["show", `${head}:${f}`],
                        { cwd: ROOT, encoding: "utf8", maxBuffer: 1 << 30, stdio: ["ignore", "pipe", "ignore"] });
  } catch (e) { return null; }   /* the file is deleted on this side */
};

/* A file this diff renames is named by its new path in the text that is compared, so a comment that says only the new path is
   no new comment. */
const renamed = git(["diff", "--name-status", "-M", "--diff-filter=R", ...range]).split("\n").filter(Boolean)
  .map((l) => l.split("\t").slice(1));
for (const [from, to] of [...renamed]) {   /* the directory they moved from, below the top level */
  const dirs = [dirname(from), dirname(to)];
  if (dirs[0].includes("/") && dirs[0] !== dirs[1] && !renamed.some(([d]) => d === dirs[0])) renamed.push(dirs);
}
const asNamedNow = (text) => renamed.reduce((t, [from, to]) => t.split(from).join(to), text);

/* Blocks that left a file this diff modifies or deletes: for each text, how many more copies the file's base
   side holds than its head side. Each departed copy excuses one arrival of the same text in another file, which
   is how a split that moves text into a new file is read as a move. */
const departed = new Map();
for (const f of git(["diff", "--name-only", "--no-renames", "--diff-filter=MD", ...range]).split("\n").filter(keep)) {
  const baseSrc = baseOf(f), headSrc = headOf(f);
  if (baseSrc === null) continue;
  const net = new Map();
  for (const b of commentsOf(f, baseSrc) || []) net.set(asNamedNow(b.text), (net.get(asNamedNow(b.text)) || 0) + 1);
  for (const b of (headSrc === null ? [] : commentsOf(f, headSrc)) || []) net.set(b.text, (net.get(b.text) || 0) - 1);
  for (const [text, n] of net) if (n > 0) departed.set(text, (departed.get(text) || 0) + n);
}

const refusals = [];
let judged = 0, unparsed = [];
for (const f of files) {
  const src = head ? git(["show", `${head}:${f}`]) : (existsSync(join(ROOT, f)) ? readFileSync(join(ROOT, f), "utf8") : null);
  if (src === null) continue;
  const blocks = commentsOf(f, src);
  if (blocks === null) { unparsed.push(f); continue; }
  const { added, dels } = untracked.has(f)
    ? { added: new Set(src.split("\n").map((_, k) => k + 1)), dels: [] }
    : hunks(f);
  judged++;
  /* A block whose exact text the base side of this file already held was MOVED, not added or grown: the diff
     shows it as new lines only because the code around it moved. Each base copy excuses one head copy. */
  const moved = new Map();
  if (!untracked.has(f)) {
    const baseSrc = baseOf(f);   /* null when the file is new on this side: nothing moved within it */
    const baseBlocks = baseSrc === null ? [] : (commentsOf(f, baseSrc) || []);
    for (const b of baseBlocks) moved.set(asNamedNow(b.text), (moved.get(asNamedNow(b.text)) || 0) + 1);
  }
  for (const b of blocks) {
    let plus = 0;
    for (let k = b.start; k <= b.end; k++) if (added.has(k)) plus++;
    if (!plus) continue;
    const minus = dels.filter((d) => d.at >= b.start - 1 && d.at <= b.end).reduce((s, d) => s + d.count, 0);
    const len = b.end - b.start + 1;
    let wasThere = (moved.get(b.text) || 0) > 0;
    if (wasThere) moved.set(b.text, moved.get(b.text) - 1);
    else if ((departed.get(b.text) || 0) > 0) { departed.set(b.text, departed.get(b.text) - 1); wasThere = true; }
    if (len > LIMIT && plus > minus && !wasThere)
      refusals.push(`${f}:${b.start}  a ${len}-line comment block was added or grown (+${plus} -${minus}); the limit is ${LIMIT}`);
    if (wasThere) continue;
    const lines = b.text.split("\n");
    lines.forEach((t, k) => {
      if (added.has(b.start + k) && t.includes("CLAUDE.md §"))
        refusals.push(`${f}:${b.start + k}  an added comment line cites \`CLAUDE.md §\`; state the rule's content instead`);
      const run = added.has(b.start + k) ? emphasisRun(t) : null;
      if (run)
        refusals.push(`${f}:${b.start + k}  an added comment line emphasizes by capital letters ("${run}"); write it in sentence case`);
    });
  }
}

const what = head ? `${base}...${head}` : `${base}...working tree`;
console.log(`[commentgate] ${what}: ${files.length} changed source file(s), ${judged} judged`);
if (unparsed.length) {
  console.log(`[commentgate] REFUSED — could not parse ${unparsed.length} JS file(s), so their comments were not judged: ${unparsed.join(", ")}`);
  process.exit(1);
}
if (refusals.length) {
  for (const r of refusals) console.log(`[commentgate] REFUSED ${r}`);
  console.log(`[commentgate] ${refusals.length} refusal(s). Shorten the comment; put history in the commit message.`);
  process.exit(1);
}
console.log("[commentgate] PASS");
