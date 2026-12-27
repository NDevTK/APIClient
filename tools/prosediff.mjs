/* Whether a diff changes comments only, answered from the program's own text and not from its author.
 *
 *   node tools/prosediff.mjs <path.rs|path.mjs|path.js|path.cjs>... [--base <rev>] [--head <rev>]
 *
 * Both sides are cut into the parts that are no comment, a Rust file by the lexer here and a script by @babel/parser, and have to be
 * equal. Each path carries a control, the head side with one statement put in, which has to differ, or the answer is void.
 * Without --head the working tree is read. Exit 0: comments only. 1: the program changed. 2: a path was not judged. 3: void. */
import { spawnSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { join, resolve } from "node:path";

const ROOT = resolve(import.meta.dirname, "..");
const end = (code, ...lines) => { for (const l of lines) console.error("[prosediff] " + l); process.exit(code); };

/* Rust's tokens but for comments, as far as a comment has to be told from them: The Rust Reference, "Comments", "Tokens". A piece
   between white space, comments and literals stands for the tokens in it. */
function rust(text) {
  const out = [];
  const token = /\s+|\/\/[^\n]*|\/\*|(?:b|c|br|cr|r)?(#*)"|b?'(?:\\(?:[^u]|u\{[^}]*\})[^']*|[^\\'])'|'?[\p{XID_Start}_]\p{XID_Continue}*|[0-9][\w.]*|[^]/uy;
  for (let at = 0; at < text.length; at = token.lastIndex) {
    token.lastIndex = at;
    const m = token.exec(text), [t, hashes] = m;
    if (t === "/*") {
      let depth = 1, i = at + 2;
      for (; depth > 0; i++) {
        if (i >= text.length) throw new Error("a block comment without an end");
        if (text.startsWith("/*", i)) { depth++; i++; } else if (text.startsWith("*/", i)) { depth--; i++; }
      }
      token.lastIndex = i;
    } else if (t.endsWith('"') && hashes !== undefined) {
      const raw = /^(?:br|cr|r)/.test(t);
      let i = token.lastIndex;
      if (raw) i = text.indexOf('"' + hashes, i) + 1 + hashes.length;
      else { while (text[i] !== '"') { if (i >= text.length) throw new Error("a string without an end"); i += text[i] === "\\" ? 2 : 1; } i++; }
      out.push(text.slice(at, i)); token.lastIndex = i;
    } else if (!/^\s|^\/\//.test(t)) out.push(t);
  }
  return out;
}
const script = (text) => babel.parse(text, { sourceType: "unambiguous", tokens: true, allowReturnOutsideFunction: true, errorRecovery: false })
  .tokens.filter((t) => t.type !== "CommentLine" && t.type !== "CommentBlock").map((t) => text.slice(t.start, t.end));

const paths = [], options = { "--base": "origin/main", "--head": null };
for (let a = process.argv.slice(2), i = 0; i < a.length; i++) {
  if (a[i] in options && a[i + 1]) options[a[i]] = a[++i];
  else if (a[i].startsWith("--")) end(2, `no option ${a[i]}`);
  else paths.push(a[i]);
}
if (!paths.length) end(2, "usage: node tools/prosediff.mjs <path>... [--base <rev>] [--head <rev>]");
const at = (rev, path) => {
  if (rev === null) return readFileSync(join(ROOT, path), "utf8");
  const r = spawnSync("git", ["show", `${rev}:${path}`], { cwd: ROOT, encoding: "utf8", maxBuffer: 1 << 28 });
  if (r.status !== 0) end(2, `${path} at ${rev}: ${(r.stderr || String(r.error)).trim()}`);
  return r.stdout;
};
const babel = paths.some((p) => /\.[cm]?js$/.test(p)) ? await import("@babel/parser") : null;
let changed = 0;
for (const path of paths) {
  const read = path.endsWith(".rs") ? rust : /\.[cm]?js$/.test(path) ? script : end(2, `${path}: only Rust and scripts are read`);
  const head = at(options["--head"], path), base = read(at(options["--base"], path)), now = read(head);
  const same = (a, b) => a.length === b.length && a.every((t, i) => t === b[i]);
  if (same(now, read(head + (read === rust ? "\nstatic CONTROL: u8 = 0;\n" : "\n;void 0;\n")))) end(3, `${path}: a statement put in was not seen`);
  const first = now.findIndex((t, i) => t !== base[i]);
  if (same(base, now)) console.log(`[prosediff] ${path}: comments only (${now.length} parts)`);
  else { changed++; console.log(`[prosediff] ${path}: the program changed, first at ${JSON.stringify(now.slice(Math.max(0, first - 3), first + 5).join(" "))}`); }
}
process.exit(changed ? 1 : 0);
