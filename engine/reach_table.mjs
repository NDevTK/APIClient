/* The reach program's function table, and the reader of its row files.
 *
 * `node engine/build.mjs native reach` links a program whose every function that survives inlining carries a
 * SanitizerCoverage entry flag (-fsanitize-coverage=func,inline-bool-flag,pc-table); engine/host/
 * reach_recorder.c maps those flags onto a row file in the reach store (below). This module names each flag once
 * per build, from the binary alone:
 *   - __sancov_pcs holds each flag's function entry address, in flag order (ld writes the link-time value of
 *     each R_X86_64_RELATIVE in place, and every entry is checked against a DWARF subprogram's low_pc);
 *   - the DWARF (llvm-dwarfdump) names that subprogram, and lists the functions inlined into it at any depth.
 * A function is identified by its definition's file, repo-relative, and its name. A flag credits its own
 * function as entered and each function inlined into it as possibly entered: an inlined body has no flag of
 * its own, and its container running is the most the program can say of it.
 *
 * Table file (<binary>.reach-table.json): { format, buildId, head, dirty (from the build stamp), guards,
 * functions: [[file, name]...], own: [index per flag], inlined: [[index...] per flag] }. */

import { spawn, spawnSync } from "node:child_process";
import { appendFileSync, closeSync, copyFileSync, existsSync, mkdirSync, openSync, readdirSync, readFileSync, readSync,
         renameSync, rmSync, statSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { createInterface } from "node:readline";
import { fileURLToPath } from "node:url";
import { readStamp } from "../tools/gate_revision.mjs";

export const REACH_TABLE_FORMAT = "apiclient-reach-table/1";
const REACH_MAGIC = "APIREACH";
const REACH_VERSION = 1;
const REACH_HEADER_BYTES = 4096;   /* reach_recorder.c's REACH_HEADER_BYTES */
const PCFLAG_FUNC_ENTRY = 1n;      /* SanitizerCoverage's pc-table flag for a function's entry block */

/* The named section's file offset and size, from readelf's section headers. */
function elfSection(bin, name) {
  const r = spawnSync("readelf", ["-SW", bin], { encoding: "utf8", maxBuffer: 1 << 26 });
  if (r.status !== 0) throw new Error(`[reach] readelf could not list ${bin}'s sections: ${r.stderr || r.error}`);
  for (const line of r.stdout.split("\n")) {
    const m = /^\s*\[\s*\d+\]\s+(\S+)\s+\S+\s+[0-9a-f]+\s+([0-9a-f]+)\s+([0-9a-f]+)\s/.exec(line);
    if (m && m[1] === name) return { off: parseInt(m[2], 16), size: parseInt(m[3], 16) };
  }
  throw new Error(`[reach] ${bin} has no ${name} section, so it is not a reach program`);
}

/* The binary's GNU build ID, as readelf prints the note. */
export function elfBuildId(bin) {
  const r = spawnSync("readelf", ["-n", bin], { encoding: "utf8", maxBuffer: 1 << 26 });
  const m = r.status === 0 && /Build ID: ([0-9a-f]+)/.exec(r.stdout);
  if (!m) throw new Error(`[reach] ${bin} carries no GNU build ID note (the reach link passes --build-id)`);
  return m[1];
}

/* The entry address of each flag's function, in flag order. */
function flagEntries(bin) {
  const pcs = elfSection(bin, "__sancov_pcs"), bools = elfSection(bin, "__sancov_bools");
  if (pcs.size % 16 || pcs.size / 16 !== bools.size)
    throw new Error(`[reach] ${bin}'s __sancov_pcs holds ${pcs.size} bytes and __sancov_bools ${bools.size}; ` +
                    `a function-entry table is one (pc, flags) pair per flag`);
  const buf = Buffer.alloc(pcs.size), fd = openSync(bin, "r");
  try { readSync(fd, buf, 0, pcs.size, pcs.off); } finally { closeSync(fd); }
  const out = [];
  for (let i = 0; i < pcs.size; i += 16) {
    const pc = buf.readBigUInt64LE(i), flags = buf.readBigUInt64LE(i + 8);
    if (flags !== PCFLAG_FUNC_ENTRY)
      throw new Error(`[reach] ${bin}'s flag ${i / 16} has pc-table flags ${flags}; under func granularity every ` +
                      `entry is a function entry`);
    out.push(pc);
  }
  return out;
}

/* Every concrete subprogram (one with a low_pc), with its identity and the identities inlined into it, read by
   streaming llvm-dwarfdump's text. A DIE line is `0x<off>:<1 + 2*depth spaces>DW_TAG_<tag>`; its attributes
   follow it, so a DIE is complete when the next DIE line arrives. */
async function dwarfSubprograms(bin) {
  const child = spawn("llvm-dwarfdump", ["--debug-info", bin], { stdio: ["ignore", "pipe", "pipe"] });
  let stderr = "";
  child.stderr.on("data", (d) => { stderr += d; });
  const exited = new Promise((res) => child.on("close", (code, signal) => res({ code, signal })));
  const named = new Map();     /* DIE offset -> { name, file, origin } for subprograms */
  const concrete = [];         /* { pc, off, inl: [origin offsets] } */
  const stack = [];            /* the open DIE at each depth */
  let compDir = null, die = null;
  const finish = () => {
    if (die === null) return;
    if (die.tag === "DW_TAG_compile_unit") compDir = die.compDir ?? null;
    if (die.tag === "DW_TAG_subprogram") {
      const file = die.file !== undefined && compDir !== null && die.file.startsWith(compDir + "/")
        ? die.file.slice(compDir.length + 1) : die.file;
      named.set(die.off, { name: die.name, file, origin: die.origin });
      if (die.pc !== undefined) die.concrete = concrete.push({ pc: die.pc, off: die.off, inl: [] }) - 1;
    }
    if (die.tag === "DW_TAG_inlined_subroutine") {
      if (die.origin === undefined) throw new Error(`[reach] the inlined subroutine at 0x${die.off.toString(16)} names no origin`);
      const owner = stack.slice(0, die.depth).reverse().find((d) => d.concrete !== undefined);
      if (owner === undefined)
        throw new Error(`[reach] the inlined subroutine at 0x${die.off.toString(16)} lies in no concrete subprogram`);
      concrete[owner.concrete].inl.push(die.origin);
    }
  };
  for await (const line of createInterface({ input: child.stdout, crlfDelay: Infinity })) {
    const t = /^0x([0-9a-f]+):( +)(DW_TAG_\w+|NULL)/.exec(line);
    if (t) {
      finish();
      const depth = (t[2].length - 1) / 2;
      stack.length = depth;
      die = t[3] === "NULL" ? null : { off: parseInt(t[1], 16), depth, tag: t[3] };
      if (die !== null) stack[depth] = die;
      continue;
    }
    if (die === null) continue;
    const a = /^\s+(DW_AT_\w+)\s+\((.*)\)$/.exec(line);
    if (!a) continue;
    if (a[1] === "DW_AT_name") die.name = JSON.parse(a[2]);
    else if (a[1] === "DW_AT_decl_file") die.file = JSON.parse(a[2]);
    else if (a[1] === "DW_AT_comp_dir") die.compDir = JSON.parse(a[2]);
    else if (a[1] === "DW_AT_low_pc") die.pc = BigInt(a[2]);
    else if (a[1] === "DW_AT_abstract_origin" || a[1] === "DW_AT_specification")
      die.origin = parseInt(/^0x([0-9a-f]+)/.exec(a[2])[1], 16);
  }
  finish();
  const { code, signal } = await exited;
  if (code !== 0) throw new Error(`[reach] llvm-dwarfdump exited ${code} (${signal}) over ${bin}: ${stderr.slice(0, 400)}`);
  return { named, concrete };
}

/* A subprogram DIE's identity, following abstract_origin to the DIE that carries the name. */
function identityOf(named, off) {
  for (let o = off, hops = 0; ; hops++) {
    const d = named.get(o);
    if (d === undefined) throw new Error(`[reach] DIE 0x${o.toString(16)} is no subprogram this table read`);
    if (d.name !== undefined) {
      if (d.file === undefined) throw new Error(`[reach] subprogram ${d.name} at 0x${o.toString(16)} has no decl_file`);
      return d.file + "\0" + d.name;
    }
    if (d.origin === undefined || hops > named.size)
      throw new Error(`[reach] subprogram 0x${off.toString(16)} reaches no named origin`);
    o = d.origin;
  }
}

/* Builds the table of the reach program `bin` and writes it beside it; `node engine/reach_table.mjs <binary>`
   writes it again for a built binary. */
export async function writeReachTable(bin) {
  const entries = flagEntries(bin);
  const { named, concrete } = await dwarfSubprograms(bin);
  const byPc = new Map();
  for (const c of concrete) {
    if (!byPc.has(c.pc)) byPc.set(c.pc, []);
    byPc.get(c.pc).push(c);
  }
  const index = new Map(), functions = [];
  const idOf = (key) => {
    if (!index.has(key)) { index.set(key, functions.length); functions.push(key.split("\0")); }
    return index.get(key);
  };
  const own = [], inlined = [];
  entries.forEach((pc, i) => {
    const at = byPc.get(pc) || [];
    if (at.length !== 1)
      throw new Error(`[reach] flag ${i} enters 0x${pc.toString(16)}, where DWARF has ${at.length} concrete ` +
                      `subprograms; each flag is one function's entry`);
    const self = idOf(identityOf(named, at[0].off));
    own.push(self);
    inlined.push([...new Set(at[0].inl.map((o) => idOf(identityOf(named, o))))].filter((f) => f !== self).sort((x, y) => x - y));
  });
  const buildId = elfBuildId(bin), stamp = readStamp(bin);
  if (stamp === null || typeof stamp.head !== "string" || !Array.isArray(stamp.dirty))
    throw new Error(`[reach] ${bin} has no build stamp, so its table could not name the revision it maps`);
  const path = bin + ".reach-table.json";
  writeFileSync(path, JSON.stringify({ format: REACH_TABLE_FORMAT, buildId, head: stamp.head, dirty: stamp.dirty,
                                       guards: entries.length, functions, own, inlined }));
  return { path, buildId, guards: entries.length, functions: functions.length };
}

export function readReachTable(path) {
  const t = JSON.parse(readFileSync(path, "utf8"));
  if (t.format !== REACH_TABLE_FORMAT || t.own.length !== t.guards || t.inlined.length !== t.guards)
    throw new Error(`[reach] ${path} is not a ${REACH_TABLE_FORMAT} table of ${t.guards} flags`);
  return t;
}

/* One row file's flags, refused unless its header names the table's program and flag count. */
export function readReachRow(path, table) {
  const b = readFileSync(path);
  if (b.length < REACH_HEADER_BYTES || b.toString("latin1", 0, 8) !== REACH_MAGIC || b.readUInt32LE(8) !== REACH_VERSION)
    throw new Error(`[reach] ${path} is not a version ${REACH_VERSION} reach row file`);
  const guards = b.readUInt32LE(12), idLen = b.readUInt32LE(16);
  const buildId = b.toString("hex", 20, 20 + idLen);
  if (buildId !== table.buildId || guards !== table.guards)
    throw new Error(`[reach] ${path} was written by build ${buildId} over ${guards} flags, and the table is ` +
                    `build ${table.buildId} over ${table.guards}`);
  if (b.length < REACH_HEADER_BYTES + guards) throw new Error(`[reach] ${path} is shorter than its ${guards} flags`);
  return b.subarray(REACH_HEADER_BYTES, REACH_HEADER_BYTES + guards);
}

/* ── The reach store ──
   A directory outside every checkout and snapshot, so what it holds outlives the program that wrote it.
   engine/frozen_snapshot.sh exports it as APICLIENT_REACH_STORE, engine/build.mjs compiles it into the reach
   program and installs that program's table in it, and engine/host/reach_recorder.c writes the rows:
     tables/<build ID>.table.json   the table of each program built with this store;
     tables/<build ID>.programs     every path a build installed that program at, one per line;
     rows/<doc>@<build ID>.reach    a fixture document's exploring run by that program. */

/* Installs the table at `path`, of the program `program` with GNU build ID `buildId`, into the reach store `store`.
   The program's path is recorded before the table lands, so a prune never sees the table without it, and a reader
   never sees a partial table. Answers the installed path. */
export function installReachTable(path, program, buildId, store) {
  const dir = join(store, "tables"), to = join(dir, buildId + ".table.json");
  const tmp = join(dir, "." + buildId + "." + process.pid + ".tmp");
  mkdirSync(dir, { recursive: true });
  appendFileSync(join(dir, buildId + ".programs"), program + "\n");
  copyFileSync(path, tmp);
  renameSync(tmp, to);
  return to;
}

/* The table of the program with build ID `buildId`, from the reach store. */
export function storedReachTable(store, buildId) {
  const path = join(store, "tables", buildId + ".table.json");
  if (!existsSync(path))
    throw new Error(`[reach] ${store} holds a row of build ${buildId} and no table for it. The build that compiled ` +
                    `this store into a program installs its table, and a prune keeps it while a row names it or ` +
                    `the program exists where it was built, so the row came from a copy of a program run elsewhere`);
  return readReachTable(path);
}

/* Every row in the reach store as { doc, buildId, path, born }. `born` is the row file's birth time, which is when
   its run created it: the recorder renames the file into place, and a rename keeps the inode. */
function reachRows(store) {
  const dir = join(store, "rows");
  if (!existsSync(dir)) return [];
  const out = [];
  for (const f of readdirSync(dir)) {
    const m = /^([a-z0-9-]+)@([0-9a-f]+)\.reach$/.exec(f);
    if (!m) continue;
    const path = join(dir, f), born = statSync(path).birthtimeMs;
    if (!(born > 0)) throw new Error(`[reach] ${path} has no birth time on this file system, so its age is unknown`);
    out.push({ doc: m[1], buildId: m[2], path, born });
  }
  return out;
}

/* Each document's newest row of `rows`, as doc -> the row itself. */
function newestOf(rows) {
  const out = new Map();
  for (const r of rows) {
    const had = out.get(r.doc);
    if (had === undefined || r.born > had.born) out.set(r.doc, r);
  }
  return out;
}

/* Each document's newest row in the reach store, as doc -> { doc, buildId, path, born }. Rows of many programs
   meet here, and each is read through its own program's table. */
export const newestReachRows = (store) => newestOf(reachRows(store));

/* Removes what no reader of the store can use: every row but each document's newest, and every table that no
   kept row names and whose programs are all gone, since only a program that exists can write a row. Answers the
   counts removed and kept. */
export function pruneReachStore(store) {
  const all = reachRows(store), newest = newestOf(all), named = new Set([...newest.values()].map((r) => r.buildId));
  let rows = 0, tables = 0, kept = 0;
  for (const r of all)
    if (newest.get(r.doc) !== r) { rmSync(r.path, { force: true }); rows++; }
  if (rows !== all.length - newest.size)
    throw new Error(`[reach] the prune removed ${rows} of ${all.length} rows over ${newest.size} documents; it keeps ` +
                    `exactly one row per document`);
  const dir = join(store, "tables");
  for (const f of existsSync(dir) ? readdirSync(dir) : []) {
    const m = /^([0-9a-f]+)\.table\.json$/.exec(f);
    if (!m) continue;
    const programs = join(dir, m[1] + ".programs");
    if (named.has(m[1]) ||
        (existsSync(programs) && readFileSync(programs, "utf8").split("\n").some((p) => p !== "" && existsSync(p)))) {
      kept++;
      continue;
    }
    rmSync(join(dir, f), { force: true });
    rmSync(programs, { force: true });
    tables++;
  }
  return { rows, tables, kept, documents: newest.size };
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  if (process.argv.length !== 3) throw new Error("usage: node engine/reach_table.mjs <reach program>");
  const t = await writeReachTable(process.argv[2]);
  console.log(`[reach] table -> ${t.path} (${t.guards} flags over ${t.functions} functions, build ID ${t.buildId})`);
}
