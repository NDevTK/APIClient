#!/usr/bin/env node
/* A dev-only assert expression that writes. Release evaluates no DCHECK or DCHECKF condition or message and no DFAILF
   argument (check.h); dev evaluates a condition on every pass and a message only before it aborts. This reads the
   program engine/build.mjs `native audit` compiles, each such expression an IR region between two markers
   (quickjs-dcheck-audit.h), in one module whose functions carry LLVM function-attrs' memory effects and this
   gate's own fixpoint of which parameters each function writes through. Refused: a region computing a value read
   after it, or writing (by a store or through a callee's parameter) a local read after it; a condition writing
   any other memory that outlives it. Counted (--census lists them): a condition calling code that may write
   memory no argument of the call reaches, or calling through a pointer. Floor: the native configuration only (no
   `__EMSCRIPTEN__` arm), and `#if APICLIENT_DEV` statements are no region. Each run first reads
   engine/tests/dcheckgate_control.c and refuses its verdict unless its positive lines are reported and its
   negative ones are not. Usage: node engine/dcheckgate.mjs [--census] [<audit program>], defaulting to this tree's
   installed one; or --rev <revision> --lane <lane>, which freezes the revision, builds its audit program in that
   lane's slot and reads it. Exit 0 with nothing refused, 1 with findings, 2 when the instrument is refused. */
import { spawn, spawnSync } from "node:child_process";
import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { createInterface } from "node:readline";
import { nativeProgramPath } from "./build_targets.mjs";

const ENGINE = import.meta.dirname;
const refuse = (why) => { console.error("[dcheckgate] REFUSED — " + why); process.exit(2); };

const CENSUS = process.argv.includes("--census");
const argv = process.argv.slice(2).filter((a) => a !== "--census");
let program, tree = join(ENGINE, ".."), rev = null;
if (argv[0] === "--rev") {
  if (argv.length !== 4 || argv[2] !== "--lane") refuse("usage: node engine/dcheckgate.mjs --rev <revision> --lane <lane>");
  rev = spawnSync("git", ["-C", tree, "rev-parse", "--verify", argv[1] + "^{commit}"], { encoding: "utf8" }).stdout.trim();
  if (!/^[0-9a-f]{40}$/.test(rev)) refuse(`${argv[1]} names no commit`);
  const frozen = spawnSync(join(ENGINE, "frozen_snapshot.sh"), [rev, argv[3], "node", "engine/build.mjs", "native", "audit"],
                           { encoding: "utf8", maxBuffer: 1 << 28 });
  const out = (frozen.stdout ?? "") + (frozen.stderr ?? "");
  const dir = /^stages\s+cd (\S+) &&/m.exec(out);
  if (frozen.status !== 0 || !dir) {
    console.error(out.split("\n").slice(-40).join("\n"));
    refuse(`the audit program of ${rev} did not build (exit ${frozen.status})`);
  }
  for (const l of out.split("\n")) if (/^(slot |distance |act |\[build\] (clang|OK))/.test(l)) console.error(l);
  tree = dir[1];
  program = nativeProgramPath("none", "audit", "none").replace(join(ENGINE, ".."), tree);
} else if (argv.length <= 1) {
  program = argv[0] ?? nativeProgramPath("none", "audit", "none");
} else refuse("usage: node engine/dcheckgate.mjs [<audit program>] | --rev <revision> --lane <lane>");

for (const f of [program, program + ".control", program + ".stamp.json"])
  if (!existsSync(f)) refuse(`${f} is absent; build it with node engine/build.mjs native audit`);
const stamp = JSON.parse(readFileSync(program + ".stamp.json", "utf8"));
if (rev !== null && (stamp.head !== rev || stamp.dirty.length !== 0))
  refuse(`${program} is stamped ${stamp.head} with ${stamp.dirty.length} dirty path(s), not the clean ${rev}`);

/* ---- reading llvm-dis text ---- */
const ENTER = "@apiclient_dcheck_audit_enter", LEAVE = "@apiclient_dcheck_audit_leave";
const VALUE = String.raw`%[-\w.$]+|%"[^"]*"`;
const VALUE_RE = new RegExp(VALUE, "g");
const NO_EFFECT = /^@llvm\.(lifetime|dbg|assume|expect|experimental\.noalias|stacksave|stackrestore|trap|ubsantrap)\b/;

/* Top-level comma split of an operand list, through (), [], {} and <> and over quoted names. */
function splitTop(s) {
  const out = [];
  let depth = 0, start = 0;
  for (let i = 0; i < s.length; i++) {
    const c = s[i];
    if (c === '"') { const j = s.indexOf('"', i + 1); i = j < 0 ? s.length : j; }
    else if ("([{<".includes(c)) depth++;
    else if (")]}>".includes(c)) depth--;
    else if (c === "," && depth === 0) { out.push(s.slice(start, i).trim()); start = i + 1; }
  }
  if (s.slice(start).trim() !== "") out.push(s.slice(start).trim());
  return out;
}
/* The text inside the parenthesis that opens at `open`, and where it closes. */
function paren(s, open) {
  let depth = 0;
  for (let i = open; i < s.length; i++) {
    const c = s[i];
    if (c === '"') { const j = s.indexOf('"', i + 1); i = j < 0 ? s.length : j; }
    else if (c === "(") depth++;
    else if (c === ")" && --depth === 0) return { inner: s.slice(open + 1, i), end: i };
  }
  throw new Error(`[dcheckgate] unbalanced parenthesis in: ${s.slice(0, 200)}`);
}
/* An operand's value with its type and parameter attributes removed: `%x`, `@g`, a constant or an expression. */
function operandValue(a) {
  const t = a.replace(/\b\w+\((?:[^()]|\([^()]*\))*\)/g, (m) => (/^(getelementptr|inttoptr|bitcast)/.test(m) ? m : " "));
  const m = new RegExp(String.raw`(${VALUE}|@[-\w.$]+|@"[^"]*"|getelementptr.*|inttoptr.*|null|undef|poison|-?\d\S*)\s*$`).exec(t.trim());
  return m ? m[1] : t.trim();
}
/* A `memory(...)` attribute as the access to each location LLVM 18 names; an absent one is readwrite. */
function memoryOf(text) {
  const all = (x) => ({ argmem: x, inaccessiblemem: x, other: x });
  if (text === undefined) return all("readwrite");
  const m = /\bmemory\(([^)]*)\)/.exec(text);
  if (!m) return all(/\breadnone\b/.test(text) ? "none" : /\breadonly\b/.test(text) ? "read" : "readwrite");
  const parts = m[1].split(",").map((p) => p.split(":").map((x) => x.trim()));
  const base = all(parts.find((p) => p.length === 1)?.[0] ?? "none");
  for (const p of parts) if (p.length === 2) base[p[0]] = p[1];
  return base;
}
const writes = (x) => x === "write" || x === "readwrite";
const named = (objs) => objs.map((o) => `${o.kind} ${o.name}`).join(" or ");
const narrower = (a, b) => Object.fromEntries(Object.keys(a).map((k) =>
  [k, writes(a[k]) && writes(b[k]) ? "write" : "read"]));

function header(line) {
  const m = /(@[-\w.$]+|@"[^"]*")\(/.exec(line);
  const p = paren(line, m.index + m[1].length);
  const group = /#(\d+)/.exec(line.slice(p.end + 1));
  const params = p.inner.trim() === "" ? [] : splitTop(p.inner).filter((x) => x !== "...");
  return { name: m[1], params, group: group ? group[1] : null,
           paramNames: params.map((q) => new RegExp(`(${VALUE})\\s*$`).exec(q)?.[1] ?? null) };
}

/* A function body as blocks of instructions, with each value's defining text and each value's users. */
function parseBody(body) {
  const blocks = [], byName = new Map(), def = new Map(), uses = new Map();
  let cur = null;
  for (let i = 0; i < body.length; i++) {
    let l = body[i];
    const label = /^([-\w.$]+|"[^"]*"):/.exec(l);
    if (label || cur === null) {
      cur = { name: "%" + (label ? label[1] : "<entry>"), insts: [], at: blocks.length };
      blocks.push(cur); byName.set(cur.name, cur);
      if (label) continue;
    }
    if (!/^\s+\S/.test(l) || /^\s*;/.test(l)) continue;
    if (/^\s+switch\b/.test(l) && l.trimEnd().endsWith("["))
      while (++i < body.length) { l += " " + body[i].trim(); if (/^\s+\]/.test(body[i])) break; }
    cur.insts.push(l.replace(/, !\w+ !\d+/g, "").replace(/\s*;.*$/, ""));
  }
  for (const b of blocks) b.insts.forEach((t, i) => {
    const d = DEF.exec(t);
    if (d) def.set(d[1], t.slice(d[0].length).replace(/^(tail |musttail |notail )/, ""));
    for (const m of (d ? t.slice(d[0].length) : t).matchAll(VALUE_RE)) {
      if (!uses.has(m[0])) uses.set(m[0], []);
      uses.get(m[0]).push(b.at + ":" + i);
    }
  });
  return { blocks, byName, def, uses };
}
const DEF = new RegExp(`^\\s+(${VALUE})\\s*=\\s*`);
const opOf = (t) => { const d = DEF.exec(t); return d ? t.slice(d[0].length).replace(/^(tail |musttail |notail )/, "")
                                                  : t.trim().replace(/^(tail |musttail |notail )/, ""); };
/* A call's callee and operand list, or null for an instruction that is no call. */
function callOf(op) {
  if (!/^call\b/.test(op)) return null;
  const cm = new RegExp(String.raw`\s(@[-\w.$]+|@"[^"]*"|${VALUE})\(`).exec(op);
  if (!cm) return { callee: null, args: [], site: null };
  const p = paren(op, cm.index + cm[0].length - 1), site = /#(\d+)/.exec(op.slice(p.end + 1));
  return { callee: cm[1], args: splitTop(p.inner), site: site ? site[1] : null };
}
/* The pointer a store or an atomic writes through. */
function writtenPointer(op) {
  if (/^store\b/.test(op)) return operandValue(splitTop(op.replace(/^store\s+(volatile\s+|atomic\s+)?/, ""))[1]);
  if (/^(atomicrmw|cmpxchg)\b/.test(op)) return operandValue(splitTop(op.replace(/^\w+\s+(volatile\s+)?(\w+\s+)?/, ""))[0]);
  return null;
}
/* Each value's set of the function's parameter indices it is a pointer derived from, through GEPs, phis, selects
   and casts (a loaded pointer is a different object, which a callee's `other` effect covers). */
function derivedFromParams(paramNames, def) {
  const from = new Map(paramNames.map((p, i) => [p, new Set([i])]));
  for (let grew = true; grew;) {
    grew = false;
    for (const [v, t] of def) {
      if (!/^(getelementptr|phi|select|bitcast|addrspacecast)\b/.test(t)) continue;
      const set = from.get(v) ?? new Set(), n = set.size;
      for (const m of t.matchAll(VALUE_RE)) for (const i of from.get(m[0]) ?? []) set.add(i);
      if (set.size > n) { from.set(v, set); grew = true; }
    }
  }
  return from;
}

/* Reads one module's text and answers its findings, keyed by `file:line`, with the sites its regions cover. */
async function scan(path) {
  const strings = new Map(), groups = new Map(), fns = new Map(), calls = [], found = [], sites = new Set();
  let regions = 0;
  const report = (r, kind, what) => found.push({ site: r.file + ":" + r.line, kind, what });

  /* Every function's parameters a pointer it writes through may derive from: `direct` by its own stores, and
     `edges` [param, callee, argument] where a derived pointer is handed on, resolved to a fixpoint at the end.
     LLVM's own readonly inference cannot answer this: function-attrs applies a call's argument effect to every
     pointer argument of the call, so a parameter only read beside a local handed to a writer is not readonly. */
  function summarize(f, g) {
    const from = derivedFromParams(f.paramNames, g.def);
    f.direct = new Set(); f.edges = [];
    for (const b of g.blocks) for (const t of b.insts) {
      const op = opOf(t), w = writtenPointer(op);
      if (w !== null) for (const i of from.get(w) ?? []) f.direct.add(i);
      const c = callOf(op);
      if (c === null || c.callee === ENTER || c.callee === LEAVE || (c.callee && NO_EFFECT.test(c.callee))) continue;
      c.args.forEach((a, j) => {
        for (const i of from.get(operandValue(a)) ?? []) {
          if (c.callee === null || c.callee.startsWith("%")) f.direct.add(i);
          else f.edges.push([i, c.callee, j, a]);
        }
      });
    }
  }

  function analyze(f, body) {
    const g = parseBody(body);
    summarize(f, g);
    if (!body.some((l) => l.includes(ENTER + "("))) return;
    const { blocks, byName, def, uses } = g;
    const params = new Set(f.paramNames);
    const succ = (t) => [...t.matchAll(new RegExp(`label (${VALUE})`, "g"))].map((m) => m[1]);
    const regionsHere = [];
    for (const b of blocks) b.insts.forEach((t) => {
      const at = t.indexOf(ENTER + "(");
      if (at < 0) return;
      const a = splitTop(paren(t, at + ENTER.length).inner).map(operandValue);
      const r = { file: strings.get(a[0]) ?? a[0], line: Number(a[1]), id: a[2], message: a[3] === "1",
                  inR: new Set(), closed: false };
      const first = succ(b.insts[b.insts.length - 1])[0], seen = new Set([first]), queue = [first];
      while (queue.length) {
        const blk = byName.get(queue.shift());
        let closes = false;
        for (let k = 0; k < blk.insts.length && !closes; k++) {
          r.inR.add(blk.at + ":" + k);
          const lt = blk.insts[k], la = lt.indexOf(LEAVE + "(");
          closes = la >= 0 && operandValue(splitTop(paren(lt, la + LEAVE.length).inner)[0]) === r.id;
        }
        if (closes) { r.closed = true; continue; }
        for (const s of succ(blk.insts[blk.insts.length - 1])) if (!seen.has(s)) { seen.add(s); queue.push(s); }
      }
      regionsHere.push(r);
    });
    regions += regionsHere.length;
    const inAny = (key) => regionsHere.some((r) => r.inR.has(key));
    const instAt = (key) => { const [b, i] = key.split(":").map(Number); return blocks[b].insts[i]; };

    /* The objects a pointer value is based on, through GEPs, phis, selects and casts. */
    function under(v, seen = new Set()) {
      v = v.trim();
      if (v.startsWith("@")) return [{ kind: "global", name: v }];
      if (/^(getelementptr|bitcast|addrspacecast)\b/.test(v)) {
        const ops = splitTop(paren(v, v.indexOf("(")).inner);
        return under(operandValue(ops[v.startsWith("getelementptr") ? 1 : 0].replace(/\s+to\s+\S+$/, "")), seen);
      }
      if (!v.startsWith("%") || seen.has(v)) return [];
      seen.add(v);
      if (params.has(v)) return [{ kind: "parameter", name: v }];
      const t = def.get(v);
      if (t === undefined) return [{ kind: "value", name: v }];
      if (/^alloca\b/.test(t)) return [{ kind: "local", name: v }];
      if (/^getelementptr\b/.test(t)) return under(operandValue(splitTop(t.replace(/^getelementptr\s+(inbounds\s+)?/, ""))[1]), seen);
      if (/^phi\b/.test(t)) return [...t.matchAll(/\[\s*([^,\]]+),/g)].flatMap((m) => under(m[1], seen));
      if (/^select\b/.test(t)) return splitTop(t.replace(/^select\s+/, "")).slice(1).flatMap((o) => under(operandValue(o), seen));
      if (/^(bitcast|addrspacecast)\b/.test(t)) return under(operandValue(t.replace(/^\w+\s+/, "").replace(/\s+to\s+\S+$/, "")), seen);
      if (/^load\b/.test(t)) return [{ kind: "loaded pointer", name: v }];
      if (/^call\b/.test(t)) return [{ kind: "returned pointer", name: v }];
      return [{ kind: "value", name: v }];
    }
    /* Whether a statement outside every assert region of this function reads a local, through any pointer
       derived from it: a load whose value is used, or a call it is handed to. A store into it reads nothing. */
    const live = new Map();
    function localLive(a) {
      if (live.has(a)) return live.get(a);
      const derived = new Set([a]);
      for (let grew = true; grew;) {
        grew = false;
        for (const [v, t] of def)
          if (!derived.has(v) && /^(getelementptr|phi|select|bitcast)\b/.test(t) &&
              [...t.matchAll(VALUE_RE)].some((m) => derived.has(m[0]))) { derived.add(v); grew = true; }
      }
      const reads = (k) => {
        const t = instAt(k), op = opOf(t), d = DEF.exec(t);
        if (/@llvm\.lifetime\./.test(op)) return false;
        if (/^load\b/.test(op) && !(uses.get(d[1]) ?? []).length) return false;   /* a `(void)x;` */
        if (/^store\b/.test(op)) return !derived.has(writtenPointer(op));
        return !/^(getelementptr|phi|select|bitcast)\b/.test(op);
      };
      const answer = [...derived].some((v) => (uses.get(v) ?? []).some((k) => !inAny(k) && reads(k)));
      live.set(a, answer);
      return answer;
    }
    const outlives = (objs) => objs.filter((o) => o.kind !== "local" || localLive(o.name));

    for (const r of regionsHere) {
      sites.add(r.file + ":" + r.line);
      if (!r.closed) report(r, "unclosed", "its region never reaches its closing marker, so this audit cannot read it");
      for (const key of r.inR) {
        const t = instAt(key), d = DEF.exec(t);
        if (d) {
          const after = (uses.get(d[1]) ?? []).find((k) => !r.inR.has(k));
          if (after !== undefined) {
            const reader = DEF.exec(instAt(after));
            report(r, "value", `computes ${d[1]}, which ${reader ? reader[1] : "a statement"} after the assert reads`);
          }
        }
        /* A message runs in a dev build only before it aborts, so only what the statements after the assert
           read of it is a defect there: a value, or a local that is then unwritten on the path that continues. */
        const ofMessage = (objs) => (r.message ? objs.filter((o) => o.kind === "local") : objs);
        const op = opOf(t), w = writtenPointer(op);
        if (w !== null) {
          const objs = ofMessage(outlives(under(w)));
          if (objs.length) report(r, "store", `stores to ${named(objs)}`);
          continue;
        }
        const c = callOf(op);
        if (c === null || c.callee === ENTER || c.callee === LEAVE || (c.callee && NO_EFFECT.test(c.callee))) continue;
        if (r.message) {
          if (c.callee === null || c.callee.startsWith("%")) continue;
          calls.push({ r, callee: c.callee, site: c.site, args: c.args.map((a) =>
            ({ text: a, objs: /^ptr\b/.test(a) ? ofMessage(outlives(under(operandValue(a)))) : [] })) });
          continue;
        }
        if (c.callee === null) { report(r, "unparsed", `makes a call this audit cannot read: ${op.slice(0, 120)}`); continue; }
        if (c.callee.startsWith("%")) { report(r, "indirect", `calls through the pointer ${c.callee}, whose effects this audit cannot decide`); continue; }
        calls.push({ r, callee: c.callee, site: c.site,
                     args: c.args.map((a) => ({ text: a, objs: /^ptr\b/.test(a) ? outlives(under(operandValue(a))) : [] })) });
      }
    }
  }

  const rl = createInterface({ input: path.stdout, crlfDelay: Infinity });
  let head = null, body = null;
  for await (const line of rl) {
    if (body !== null) {
      if (line === "}") { analyze(head, body); body = null; } else body.push(line);
    } else if (line.startsWith("define ")) {
      head = header(line); fns.set(head.name, head); body = [];
    } else if (line.startsWith("declare ")) {
      const h = header(line); fns.set(h.name, h);
    } else if (line.startsWith("attributes #")) {
      const m = /^attributes #(\d+) = \{(.*)\}\s*$/.exec(line);
      groups.set(m[1], m[2]);
    } else {
      const s = /^(@[-\w.$]+|@"[^"]*") = .*?constant \[\d+ x i8\] c"(engine\/[^"\\]*)\\00"/.exec(line);
      if (s) strings.set(s[1], s[2]);
    }
  }

  const memory = (f) => memoryOf(f.group === null ? undefined : groups.get(f.group));
  /* Whether `f` may write through its parameter `i`: a definition by its summary's fixpoint, a declaration by its
     declared argument effect and the parameter's own attributes. */
  const through = new Map();
  const declared = (f, i) => writes(memory(f).argmem) && !/\b(readonly|readnone)\b/.test(f.params[i] ?? "");
  for (const f of fns.values()) if (f.direct) for (const i of f.direct) through.set(f.name + "#" + i, true);
  for (let grew = true; grew;) {
    grew = false;
    for (const f of fns.values()) {
      if (!f.edges) continue;
      for (const [i, callee, j, text] of f.edges) {
        const key = f.name + "#" + i;
        if (through.get(key)) continue;
        const g = fns.get(callee);
        const w = /\b(readonly|readnone)\b/.test(text) ? false
                : g === undefined ? true : g.direct ? through.get(callee + "#" + j) === true : declared(g, j);
        if (w) { through.set(key, true); grew = true; }
      }
    }
  }
  for (const c of calls) {
    const f = fns.get(c.callee), name = c.callee.slice(1);
    if (f === undefined) { report(c.r, "unknown", `calls ${name}, which this program does not declare`); continue; }
    let mem = memory(f);
    if (c.site !== null && /\bmemory\(/.test(groups.get(c.site) ?? "")) mem = narrower(mem, memoryOf(groups.get(c.site)));
    if (c.r.message) mem = { argmem: mem.argmem, inaccessiblemem: "none", other: "none" };
    if (writes(mem.other)) { report(c.r, "other", `calls ${name}, which may write memory no argument reaches`); continue; }
    if (writes(mem.inaccessiblemem)) { report(c.r, "inaccessible", `calls ${name}, which may write state no pointer reaches (an allocator's, a stream's)`); continue; }
    if (!writes(mem.argmem)) continue;
    c.args.forEach((a, i) => {
      if (a.objs.length === 0 || /\b(readonly|readnone)\b/.test(a.text)) return;
      if (!(f.direct ? through.get(f.name + "#" + i) === true : declared(f, i))) return;
      report(c.r, "argument", `hands ${named(a.objs)} to ${name}'s parameter ${i + 1}, which ${name} may write through`);
    });
  }
  return { found, sites, regions };
}

function disassemble(file) {
  const p = spawn("llvm-dis", [file, "-o", "-"], { stdio: ["ignore", "pipe", "inherit"] });
  const done = new Promise((res) => p.on("close", (code) => res(code)));
  return { stdout: p.stdout, done };
}
async function read(file) {
  const d = disassemble(file), result = await scan(d);
  if (await d.done !== 0) refuse(`llvm-dis could not read ${file}`);
  return result;
}

/* The controls: each asserting line of the control unit, by the first word of its message. */
const controlSrc = join(tree, "engine", "tests", "dcheckgate_control.c");
const expect = new Map();
readFileSync(controlSrc, "utf8").split("\n").forEach((l, i) => {
  const m = /\b(?:DCHECKF?|DFAILF)\s*\(.*"(positive|negative):/.exec(l);
  if (m) expect.set("engine/tests/dcheckgate_control.c:" + (i + 1), m[1]);
});
const control = await read(program + ".control");
const wrong = [];
for (const [site, want] of expect) {
  const got = control.found.filter((f) => f.site === site);
  if (!control.sites.has(site)) wrong.push(`${site} (${want}) is no region the audit read`);
  else if ((want === "positive") !== (got.length > 0))
    wrong.push(`${site} (${want}) answered ${got.length ? got.map((f) => f.what).join("; ") : "nothing"}`);
}
for (const f of control.found) if (!expect.has(f.site)) wrong.push(`${f.site} is no control line and answered ${f.what}`);
if (expect.size === 0 || wrong.length)
  refuse(`the controls in ${controlSrc} did not answer as stated, so no verdict is read:\n  ` + wrong.join("\n  "));

const { found, sites, regions } = await read(program);
/* A condition calling a function that may write memory no argument of the call reaches (a global, the heap
   through a loaded pointer, an allocator's state) or calling through a pointer is counted, and listed with
   --census, rather than refused: whether a statement after it reads that state is not decided here. */
const CENSUS_KINDS = new Set(["other", "inaccessible", "indirect"]);
const unique = new Map();
for (const f of found) {
  const key = (f.site + " " + f.what).replace(/(@|%)([-\w$]+)\.\d+\b/g, "$1$2");
  if (!unique.has(key)) unique.set(key, f);
}
const bySite = (census) => {
  const m = new Map();
  for (const f of unique.values()) if (CENSUS_KINDS.has(f.kind) === census) {
    if (!m.has(f.site)) m.set(f.site, []);
    m.get(f.site).push(f);
  }
  return m;
};
const refused = bySite(false), census = bySite(true);
const kinds = (m) => {
  const k = {};
  for (const fs of m.values()) for (const f of fs) k[f.kind] = (k[f.kind] ?? 0) + 1;
  return Object.entries(k).map(([n, c]) => `${c} ${n}`).join(", ") || "none";
};
const list = (m, what) => {
  for (const site of [...m.keys()].sort())
    console.log(`${site}: ${what} ` + [...new Set(m.get(site).map((f) => f.what))].join("; "));
};
/* A site is the line an assert's invocation ends on, which is clang's `__LINE__` for a macro call over lines. */
if (CENSUS) list(census, "the condition of the assert ending here");
list(refused, "a dev-only expression of the assert ending here");
console.log(`[dcheckgate] ${refused.size} site(s) refused (${kinds(refused)}); census ${census.size} site(s) whose ` +
            `condition calls code that may write state it does not name (${kinds(census)}; --census lists them); ` +
            `over ${sites.size} assert site(s) in ${regions} region(s) of ${program} (head ${stamp.head}); ` +
            `controls: ${expect.size} lines answered as stated`);
process.exit(refused.size === 0 ? 0 : 1);
