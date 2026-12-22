/* What a roll of the followed Chromium (docs/spec/network-stack.md) has to look at: the upstream files this tree
 * cites whose content differs between two Chrome versions, with where it cites them, and the pins the versions'
 * DEPS and directories move. It reads gitiles' listings of Chromium and of the quiche and BoringSSL revisions each
 * version's DEPS names, so a file is compared by its git blob id and nothing is cloned.
 *
 *   node engine/chrome_roll.mjs --stable                     the newest stable Chrome beside the followed one
 *   node engine/chrome_roll.mjs <from> <to> --dir <scratch>  the report; the listings and roll.json go to <scratch>
 *     --diffs                 also writes each changed file's unified diff under <scratch>/diffs
 *     --move                  moves the cited revision in this tree's comments whose every cited file is unchanged
 *     --reviewed <file>       upstream paths, one a line, whose diffs were read and ported: --move takes them too
 * A name it cannot place in one upstream file is listed, never dropped. */

import { spawnSync } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { curl, followedChromium, gitilesJson, treeIds } from "./chromium_dir.mjs";

const ROOT = resolve(import.meta.dirname, "..");
const VERSION = /^\d+\.\d+\.\d+\.\d+$/;
const REPOS = {
  chromium: { url: "https://chromium.googlesource.com/chromium/src/+/" },
  quiche: { url: "https://quiche.googlesource.com/quiche/+/", pin: "quiche_revision" },
  boringssl: { url: "https://boringssl.googlesource.com/boringssl/+/", pin: "boringssl_revision" },
};
/* Tracked files that name upstream sources without following them: vendored text, spec indexes and history. */
const NOT_OURS = /^(engine\/qjs\/|engine\/specindex\/|docs\/claude-record\.md|testing\/(corpus|tree_construction)\/)/;
/* Whose ports sit in which directory, for a name two repositories both hold. */
const BORINGSSL_PORTS = /^host\/net_stack\/src\/(crypto|pki|ssl|third_party\/fiat)\//;

const fail = (msg) => { console.error("[chrome_roll] " + msg); process.exit(2); };

/* The newest stable Chrome for Testing, which has a build for each OS the measure jobs run on. */
function newestStable() {
  const url = "https://googlechromelabs.github.io/chrome-for-testing/last-known-good-versions.json";
  const v = JSON.parse(curl(url, "Chrome for Testing's versions").toString("utf8")).channels?.Stable?.version;
  if (!VERSION.test(v ?? "")) fail("Chrome for Testing names no Stable version");
  return v;
}

/* Every file of `repo` at `rev`: path -> { id, mode }. Kept in `dir`, since a revision's listing never changes. */
function listing(dir, name, rev) {
  const kept = join(dir, "tree-" + name + "-" + rev + ".tsv");
  if (!existsSync(kept)) {
    const at = VERSION.test(rev) ? "refs/tags/" + rev : rev;
    const json = gitilesJson(curl(REPOS[name].url + at + "/?format=JSON&recursive=1", name + " at " + rev));
    writeFileSync(kept, json.entries.map((e) => e.mode.toString(8) + "\t" + e.id + "\t" + e.name + "\n").join(""));
  }
  const files = new Map();
  for (const line of readFileSync(kept, "utf8").split("\n")) {
    if (line === "") continue;
    const [mode, id, path] = line.split("\t");
    files.set(path, { id, mode });
  }
  if (files.size === 0) fail(name + " at " + rev + " lists no file");
  return files;
}

function deps(dir, tag) {
  const kept = join(dir, "DEPS-" + tag);
  if (!existsSync(kept))
    writeFileSync(kept, Buffer.from(
      curl(REPOS.chromium.url + "refs/tags/" + tag + "/DEPS?format=TEXT", "DEPS " + tag).toString("utf8"), "base64"));
  return readFileSync(kept, "utf8");
}

const depsRevision = (text, name) =>
  new RegExp("'" + name + "':\\s*'([0-9a-f]{40})'").exec(text)?.[1] ?? fail("DEPS names no " + name);

/* DEPS' revisions by the name that carries each: a variable's, or the checkout path's for a literal one. */
function depsPins(text) {
  const pins = new Map();
  let path = null;
  for (const line of text.split("\n")) {
    path = /^ {2}'(src\/[^']+)'\s*:/.exec(line)?.[1] ?? path;
    const m = /'(\w+)':\s*'([0-9a-f]{40})'/.exec(line);
    if (m) pins.set(m[1], m[2]);
    else if (path !== null) for (const [rev] of line.matchAll(/\b[0-9a-f]{40}\b/g)) pins.set(path, rev);
  }
  return pins;
}

const git = (...args) => {
  const r = spawnSync("git", ["-C", ROOT, ...args], { maxBuffer: 1 << 30 });
  if (r.status !== 0) fail("git " + args.join(" ") + ": " + r.stderr);
  return r.stdout.toString("utf8");
};

/* This tree's text files that may cite an upstream one. */
function ourFiles() {
  const all = git("ls-files", "-z").split("\0").filter((f) => f !== "");
  const binary = /\.(png|jpe?g|webp|gif|avif|ico|woff2?|ttf|otf|gz|br|zst|zip|wasm|der|bin|pdf|mp4|webm|cur|bmp)$/i;
  const files = [];
  for (const path of all) {
    if (NOT_OURS.test(path) || binary.test(path) || !existsSync(join(ROOT, path))) continue;
    let text;
    try { text = readFileSync(join(ROOT, path), "utf8"); } catch (e) { if (e.code === "EISDIR") continue; throw e; }
    if (!text.includes("\0")) files.push({ path, text });
  }
  return { files, names: new Set(all.map((f) => f.slice(f.lastIndexOf("/") + 1))) };
}

const SOURCE_NAME =
  /[A-Za-z0-9_][A-Za-z0-9_./+-]*\.(?:\{h,cc\}|\{cc,h\}|cc\.inc|cc|h|mm|c|inc|pl|S|json5?|textproto|proto|mojom|gperf|dat|idl|sb|py|gn)(?!\w)/g;
const spellings = (token) => {
  const brace = /\.\{(\w+),(\w+)\}$/.exec(token);
  return brace ? [1, 2].map((i) => token.slice(0, brace.index + 1) + brace[i]) : [token];
};

/* Places a name this tree's file `ours` spells among the upstream files of the from-listing: the file, several
   candidates, or nothing for a name that is no upstream file's. */
function place(token, ours, trees, byName, ourNames) {
  const name = token.slice(token.lastIndexOf("/") + 1), base = token.replace(/^(\.\.?\/)+/, "");
  const bare = !base.includes("/");
  if (bare && (ourNames.has(name) || !/\.(cc|h|mm|inc|gperf|dat|sb|json5)$/.test(name))) return [];
  if (existsSync(join(ROOT, base)) || existsSync(join(ROOT, "engine/host/browser", base)) ||
      existsSync(join(ROOT, "engine/host", base))) return [];
  const all = byName.get(name) ?? [];
  const order = BORINGSSL_PORTS.test(ours) ? ["boringssl", "chromium", "quiche"] : ["chromium", "quiche", "boringssl"];
  for (const repo of order) if (!bare && trees[repo].from.has(base)) return [{ repo, path: base }];
  let found = bare ? all : all.filter((f) => f.path.endsWith("/" + base));
  if (found.length > 1 && BORINGSSL_PORTS.test(ours) && found.some((f) => f.repo === "boringssl"))
    found = found.filter((f) => f.repo === "boringssl");
  if (found.length > 1 && !ours.startsWith("engine/")) {
    const near = found.filter((f) => /^(net|base|url|crypto|sandbox|services\/network|components|quiche)\//.test(f.path));
    if (near.length) found = near;
  }
  if (found.length > 1) {
    const dir = dirname(ours).split("/").at(-1), near = found.filter((f) => dirname(f.path).split("/").at(-1) === dir);
    if (near.length) found = near;
  }
  return found;
}

const state = (tree, path) => {
  const a = tree.from.get(path)?.id, b = tree.to.get(path)?.id;
  return a === b ? "same" : b === undefined ? "removed" : a === undefined ? "added" : "changed";
};
/* A cited implementation is ported with its header, so either differing concerns the port. */
function pair(path) {
  const m = /^(.*)\.(h|cc|mm)$/.exec(path);
  return m ? [path, ...["h", "cc"].filter((e) => e !== m[2]).map((e) => m[1] + "." + e)] : [path];
}
const testsOf = (path) => {
  const m = /^(.*)\.(h|cc|mm)$/.exec(path);
  return m && !/_(unit)?test$/.test(m[1]) ? [m[1] + "_unittest.cc", m[1] + "_test.cc"] : [];
};

function report(from, to, dir, { diffs, move, reviewed }) {
  mkdirSync(dir, { recursive: true });
  const text = { from: deps(dir, from), to: deps(dir, to) }, trees = {}, revs = {};
  for (const [name, { pin }] of Object.entries(REPOS)) {
    revs[name] = pin ? { from: depsRevision(text.from, pin), to: depsRevision(text.to, pin) } : { from, to };
    trees[name] = { from: listing(dir, name, revs[name].from), to: listing(dir, name, revs[name].to) };
  }
  const byName = new Map();
  for (const repo of Object.keys(REPOS)) for (const path of trees[repo].from.keys()) {
    const name = path.slice(path.lastIndexOf("/") + 1);
    if (!byName.has(name)) byName.set(name, []);
    byName.get(name).push({ repo, path });
  }
  const { files, names } = ourFiles();

  const cited = new Map(), unplaced = new Map();
  const cite = (repo, path, where) => {
    const key = repo + ":" + path;
    if (!cited.has(key)) cited.set(key, { repo, path, state: state(trees[repo], path), where: [] });
    cited.get(key).where.push(where);
  };
  for (const ours of files) ours.text.split("\n").forEach((line, i) => {
    for (const [token] of line.matchAll(SOURCE_NAME)) for (const name of spellings(token)) {
      const found = place(name, ours.path, trees, byName, names), where = ours.path + ":" + (i + 1);
      if (found.length === 1) {
        const { repo, path } = found[0];
        cite(repo, path, where);
        for (const other of pair(path).slice(1)) if (trees[repo].from.has(other) || trees[repo].to.has(other))
          if (state(trees[repo], other) !== "same") cite(repo, other, where);
      } else if (found.length > 1 && found.some((f) => state(trees[f.repo], f.path) !== "same")) {
        if (!unplaced.has(name)) unplaced.set(name, { name, candidates: found, where: [] });
        unplaced.get(name).where.push(where);
      }
    }
  });
  const differing = [...cited.values()].filter((c) => c.state !== "same")
    .sort((a, b) => (a.repo + a.path < b.repo + b.path ? -1 : 1));
  for (const c of differing) {
    c.where = [...new Set(c.where)];
    c.tests = testsOf(c.path).filter((t) => state(trees[c.repo], t) !== "same" && !cited.has(c.repo + ":" + t));
  }

  /* A pin is a revision or a directory's tree id this tree spells: DEPS names the first, the listings the second. */
  const spelled = new Map();
  for (const f of files) for (const [id] of f.text.matchAll(/\b[0-9a-f]{40}\b/g)) {
    if (!spelled.has(id)) spelled.set(id, new Set());
    spelled.get(id).add(f.path);
  }
  const pins = [], after = depsPins(text.to);
  for (const [name, rev] of depsPins(text.from))
    if (spelled.has(rev) && after.get(name) !== rev)
      pins.push({ name: "DEPS " + name, from: rev, to: after.get(name) ?? null, where: [...spelled.get(rev)] });
  const ids = (side) => treeIds([...trees.chromium[side]].map(([path, f]) => ({ path, ...f })));
  const dirs = { from: ids("from"), to: ids("to") };
  for (const [path, id] of dirs.from)
    if (spelled.has(id) && dirs.to.get(path) !== id)
      pins.push({ name: "directory " + path, from: id, to: dirs.to.get(path) ?? null, where: [...spelled.get(id)] });

  const result = { from, to, revisions: revs, pins, differing, unplaced: [...unplaced.values()],
                   cited: cited.size, same: cited.size - differing.length };
  if (diffs) writeDiffs(dir, differing, revs, trees);
  if (move) result.moved = moveCitations(files, revs, trees, byName, names, reviewed);
  writeFileSync(join(dir, "roll.json"), JSON.stringify(result, null, 1));
  return result;
}

/* One file's bytes at a revision, kept under `dir`. */
function source(dir, repo, rev, path) {
  const kept = join(dir, "src", repo + "-" + rev, path);
  if (!existsSync(kept)) {
    const at = VERSION.test(rev) ? "refs/tags/" + rev : rev;
    const bytes = Buffer.from(curl(REPOS[repo].url + at + "/" + path + "?format=TEXT", path).toString("utf8"), "base64");
    mkdirSync(dirname(kept), { recursive: true });
    writeFileSync(kept, bytes);
  }
  return kept;
}

function writeDiffs(dir, differing, revs, trees) {
  for (const c of differing) for (const path of [c.path, ...c.tests]) {
    const side = (s) => (trees[c.repo][s].has(path) ? source(dir, c.repo, revs[c.repo][s], path) : "/dev/null");
    const r = spawnSync("diff", ["-u", "-p", side("from"), side("to")], { maxBuffer: 1 << 28 });
    if (r.status !== 1) fail("diff " + path + ": exit " + r.status);
    const out = join(dir, "diffs", c.repo, path + ".diff");
    mkdirSync(dirname(out), { recursive: true });
    writeFileSync(out, r.stdout);
    const lines = r.stdout.toString("utf8").split("\n").slice(2);
    const count = (ch) => lines.filter((l) => l.startsWith(ch)).length;
    (c.lines ??= {})[path] = "+" + count("+") + " -" + count("-");
  }
}

/* Moves `at <revision>`, `(<revision>)` and `, <revision>)` in a comment to the new revision where every upstream
   file the comment names before it is unchanged or reviewed. "Chrome <version>" names what was measured and
   stays. */
function moveCitations(files, revs, trees, byName, names, reviewed) {
  const moved = [], left = [], short = (rev) => (VERSION.test(rev) ? rev : rev.slice(0, 8));
  for (const ours of files) {
    if (!/^(host|testing\/native|engine\/host)\//.test(ours.path)) continue;
    let out = "", at = 0;
    for (const [repo, { from, to }] of Object.entries(revs)) {
      const rev = "(" + from + "|" + short(from) + ")\\b";
      const seen = new RegExp("(?<=\\b(?:at|tag)(?: Chromium)? |\\()" + rev + "|(?<=, )" + rev + "(?=\\))", "g");
      const text = ours.text;
      out = ""; at = 0;
      for (const m of text.matchAll(seen)) {
        const line = text.slice(0, m.index).split("\n").length;
        const before = commentBefore(text, m.index);
        const cites = [...before.matchAll(SOURCE_NAME)].flatMap(([t]) => spellings(t))
          .flatMap((t) => place(t, ours.path, trees, byName, names)).filter((f) => f.repo === repo);
        const open = cites.flatMap((f) => pair(f.path)).filter((p) =>
          (trees[repo].from.has(p) || trees[repo].to.has(p)) && state(trees[repo], p) !== "same" &&
          !reviewed.has(p));
        const ok = cites.length > 0 && open.length === 0 && !/Chrome(?: for Testing)? \(?$/.test(text.slice(0, m.index));
        (ok ? moved : left).push({ where: ours.path + ":" + line, repo, open });
        if (!ok) continue;
        out += text.slice(at, m.index) + (m[0] === from ? to : short(to));
        at = m.index + m[0].length;
      }
      ours.text = out + text.slice(at);
    }
    if (ours.text !== readFileSync(join(ROOT, ours.path), "utf8")) writeFileSync(join(ROOT, ours.path), ours.text);
  }
  return { moved, left };
}

/* The comment `index` is in, up to it: back over lines that carry the same comment, or to the line's start. */
function commentBefore(text, index) {
  const lines = text.slice(0, index).split("\n");
  let i = lines.length - 1;
  const cont = (l) => /^\s*(\/\/|\*|\/\*|#)/.test(l);
  while (i > 0 && cont(lines[i]) && !/^\s*\/\*/.test(lines[i]) && cont(lines[i - 1])) i--;
  return lines.slice(i).join("\n");
}

function print(r) {
  console.log("Chrome " + r.from + " -> " + r.to);
  for (const repo of ["quiche", "boringssl"])
    console.log("  " + repo + " " + r.revisions[repo].from + " -> " + r.revisions[repo].to);
  console.log(r.cited + " cited upstream files, " + r.same + " the same, " + r.differing.length + " not:");
  for (const c of r.differing) {
    console.log("  " + c.repo + " " + c.path + (c.state === "changed" ? "" : " (" + c.state + ")") +
                (c.lines ? " " + c.lines[c.path] : "") + "  <- " + c.where.slice(0, 4).join(", ") +
                (c.where.length > 4 ? ", and " + (c.where.length - 4) + " more" : ""));
    for (const t of c.tests) console.log("      its tests, uncited: " + t);
  }
  console.log(r.pins.length + " pins the new version moves:");
  for (const p of r.pins) console.log("  " + p.name + " " + p.from + " -> " + (p.to ?? "gone") + "  <- " + p.where.join(", "));
  console.log(r.unplaced.length + " names with several upstream files, one of which changed:");
  for (const u of r.unplaced)
    console.log("  " + u.name + "  <- " + u.where[0] + "  (" + u.candidates.slice(0, 3).map((c) => c.path).join(", ") +
                (u.candidates.length > 3 ? ", and " + (u.candidates.length - 3) + " more" : "") + ")");
  if (r.moved) {
    console.log(r.moved.moved.length + " citations moved, " + r.moved.left.length + " left:");
    for (const l of r.moved.left) console.log("  " + l.where + " " + l.repo + " " + l.open.join(", "));
  }
}

const args = process.argv.slice(2), has = (f) => args.includes(f);
const value = (f) => (has(f) ? args[args.indexOf(f) + 1] ?? fail(f + " takes a value") : null);
if (has("--stable")) {
  const followed = followedChromium(), stable = newestStable();
  console.log("followed " + followed + "\nstable " + stable);
} else {
  const [from, to] = args, dir = value("--dir");
  if (!VERSION.test(from ?? "") || !VERSION.test(to ?? "") || dir === null)
    fail("usage: node engine/chrome_roll.mjs --stable | <from> <to> --dir <scratch> [--diffs] [--move] [--reviewed <file>]");
  const listed = value("--reviewed");
  const reviewed = new Set(listed === null ? [] : readFileSync(listed, "utf8").split("\n").map((l) => l.trim()));
  print(report(from, to, resolve(dir), { diffs: has("--diffs"), move: has("--move"), reviewed }));
}
