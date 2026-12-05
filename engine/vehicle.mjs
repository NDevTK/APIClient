/* The vehicle comparison: one fixture document run on the native development host and on the shipped WASM
 * build through one entry (test_forced.c's `--doc <name>`), and the two runs' answers and work compared:
 *   - the statements asked (the row names of the @H table): a property of the program, so always;
 *   - the crash identity (engine/abort_record.mjs): when both runs crashed, and when one crashed while the
 *     other reached its final table, since a completed run executed every flow the crashing one could have;
 *   - each statement's value in the final @H table (the one printed after `@RESULT`) and the fixture's own
 *     verdict line: when both runs completed;
 *   - every @H table paired by the `@HEVENTS` work total it was composed at, and, when both runs completed, the
 *     work rows of their terminal frontier censuses and `_workRetired` (`workRows`): only when both hosts
 *     announce the same `@QUANTUM` slice, because slices that end at different points interleave flows
 *     differently and the two runs then take different paths through one document.
 *   node engine/vehicle.mjs --native <bin> --wasm <qjs.js> [--wasm-node <node>] [--cpu <s>] [--jobs <n>]
 *                           --out <dir> <doc>...
 * runs each named document on both hosts under the CPU budget and prints one comparison per document;
 * abiReading and compareAbiRuns compare one document run through the `qjs_*` ABI on both hosts. */

import { spawn } from "node:child_process";
import { existsSync, mkdirSync, readFileSync } from "node:fs";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";
import { probeTables } from "./probe_rows.mjs";
import { crashIdentity } from "./abort_record.mjs";

/* The fixture's verdict sentences, in test_forced.c's main() after the final table. */
const VERDICTS = [["PASS:", "PASS"], ["FAIL:", "FAIL"], ["[test-forced] NOT ASKED", "NOT ASKED"],
                  ["LIFECYCLE:", "LIFECYCLE"]];

/* The fixture arguments that run document `doc`: `min` names test_forced.c's minimal document (`--min`), any
   other name a `--doc <name>`. */
export const fixtureDocArgs = (doc) => doc === "min" ? ["--min"] : ["--doc", doc];
/* The node flags every spawn of a WASM artifact passes: both links use JS Promise Integration (engine/build.mjs's
   LDFLAGS_SMOKE and LDFLAGS_ABI), which emsdk's node ships behind a flag. */
export const JSPI_NODE_FLAGS = ["--experimental-wasm-jspi"];

/* The census rows that are work or its input, read off the census itself so a kind added to
   core/timing/thread_work.h is compared without an entry here. Thread CPU (`tw…Us`) is a host's price, not work. */
const CENSUS_NAMED = ["pickDigest", "steps", "stepWork", "serviceWork"];
const censusRows = (c) => [...CENSUS_NAMED, ...Object.keys(c).filter((k) => /^tw[A-Z]/.test(k) && !k.endsWith("Us"))];

/* The work two completed runs of one document retired: every work row of their terminal frontier censuses and
   the result documents' `_workRetired`, compared. `sides` names the two runs. Answers `{ rows, differing }`,
   where `differing` lists each differing row as `row=a|b`. Engine work is a function of the flow's path, so two
   runs that took the same path agree on every row. */
export function workRows(doc, a, b, sides) {
  for (const [r, s] of [[a, sides[0]], [b, sides[1]]])
    if (r.cold === null || !r.cold.terminal || !Number.isInteger(r.retired))
      throw new Error(`${doc}: the ${s} run's work was compared with no terminal census or no \`_workRetired\` — ` +
                      `a caller compares work only between completed runs`);
  const ac = a.cold.census, bc = b.cold.census, rows = censusRows(ac), differing = [];
  for (const k of censusRows(bc)) if (!rows.includes(k)) rows.push(k);
  for (const k of rows) {
    if (!Number.isInteger(ac[k]) || !Number.isInteger(bc[k]))
      throw new Error(`${doc}: the frontier census row \`${k}\` is ${JSON.stringify(ac[k])} in the ${sides[0]} run ` +
                      `and ${JSON.stringify(bc[k])} in the ${sides[1]} run — solver/metrics/cold.def declares one ` +
                      `integer row for every run, so a composer and this reader disagree`);
    if (ac[k] !== bc[k]) differing.push(`${k}=${ac[k]}|${bc[k]}`);
  }
  if (a.retired !== b.retired) differing.push(`_workRetired=${a.retired}|${b.retired}`);
  return { rows, differing };
}

/* The slice an `@QUANTUM` line announces (solver/quantum.c's quantum_json), as the text two hosts compare: the work
   budget, which is the whole slice on every host (a host turn ends none). `price` and `priceIsCpu` name the clock
   census rows are priced on, which is not the slice, so they are left out. */
function sliceOf(text, where) {
  const j = JSON.parse(text);
  if (!Number.isInteger(j.sliceWork))
    throw new Error(`${where}: an @QUANTUM line carries no integer \`sliceWork\`: ${text} — ` +
                    `solver/quantum.c's quantum_json composes it, so the composer and this reader disagree`);
  return `${j.sliceWork} work units`;
}

/* One run's reading. `out` is the run's whole captured output, `signal` its terminating signal or null, and
   `where` names the artifact for the one throw probeTables can make. A final line with no newline is a write
   the run was killed in the middle of, and is not read. */
export function vehicleReading(out, signal, where) {
  const lines = out.split("\n");
  if (!out.endsWith("\n")) lines.pop();
  const tables = [];
  let work = null, completed = false, verdict = null, quantum = null, cold = null, retired = null;
  for (const line of lines) {
    if (line.startsWith("@HEVENTS ")) { work = JSON.parse(line.slice("@HEVENTS ".length)).schedEvents; continue; }
    if (line.startsWith("@RESULT ")) {
      completed = true;
      const r = JSON.parse(line.slice(8));
      if (!r._cold || typeof r._cold !== "object")
        throw new Error(`${where}: the result document carries no \`_cold\` census — solver/result.c composes ` +
                        `it into every result, so the composer and this reader disagree`);
      cold = { census: r._cold, terminal: true };
      retired = r._workRetired;
      if (!Number.isInteger(retired))
        throw new Error(`${where}: the result document carries no integer \`_workRetired\` — solver/result.c ` +
                        `composes it into every result, so the composer and this reader disagree`);
      continue;
    }
    if (line.startsWith("@QUANTUM ")) { if (quantum === null) quantum = sliceOf(line.slice(9), where); continue; }
    if (line.startsWith("@COLD {")) {
      if (!completed) cold = { census: JSON.parse(line.slice(6)), terminal: false };
      continue;
    }
    if (line.startsWith("@H ")) {
      const t = probeTables(line, where);
      if (t.length) tables.push({ row: t[0], work, final: completed });
      work = null;
      continue;
    }
    if (completed && verdict === null)
      for (const [head, word] of VERDICTS) if (line.startsWith(head)) verdict = word;
  }
  /* A run is complete when its verdict sentence is out: one that crashed or was killed between @RESULT and
     the verdict has no final answer. One that ended on neither and still printed none is a disagreement. */
  const crash = crashIdentity(out, signal);
  if (completed && verdict === null && crash === null && signal === null)
    throw new Error(`${where}: the run printed @RESULT, ended on no crash and no signal, and printed none of ` +
                    `test_forced.c's verdict sentences after it — main() prints one on every completion, so ` +
                    `the emitter and this reader disagree`);
  const finals = verdict === null ? [] : tables.filter((t) => t.final);
  return { tables, final: finals.length ? finals[finals.length - 1].row : null, verdict, crash, quantum,
           work: coldWork(cold, where), cold, retired };
}

/* The work the run retired: every unit the event loop's clock banked under a flow, the units retired with no
   flow running (discarded), and the part of both that is host work charged in the opcode unit
   (core/timing/thread_work.h). A completed run's is the result document's own census, taken at completion;
   an incomplete run's is its last @COLD census, a floor (`terminal` false). Null where there is no census. */
function coldWork(cold, where) {
  if (cold === null) return null;
  const c = cold.census;
  for (const k of ["twBankedUnits", "twChargedUnits", "twDiscardedUnits"])
    if (!Number.isInteger(c[k]))
      throw new Error(`${where}: the frontier census carries no integer \`${k}\` — solver/metrics/cold.def ` +
                      `declares it, so the composer and this reader disagree`);
  const retired = c.twBankedUnits + c.twDiscardedUnits;
  return { retired, charged: c.twChargedUnits, opcodes: retired - c.twChargedUnits, terminal: cold.terminal };
}

/* The first statement, in `a`'s order, whose value differs between two tables of one program. */
function firstDiffering(a, b) {
  for (const k of Object.keys(a)) if (a[k] !== b[k]) return k;
  for (const k of Object.keys(b)) if (!(k in a)) return k;
  return null;
}

const workText = (r) => r.work === null ? "no frontier census"
  : `${r.work.retired} units retired${r.work.terminal ? " at completion" : " by the last census (a floor)"} ` +
    `(${r.work.opcodes} opcodes, ${r.work.charged} charged host work)`;

/* The comparison of one document's two readings: `{ defect, answered, compared, uncompared, work }`, where
   `defect` is null or the first disagreement, naming the document and the statement, and `answered` says
   whether the crashes or the final answers were compared at all. */
export function compareVehicle(doc, nat, veh) {
  const compared = [], uncompared = [];
  let defect = null, answered = false;
  const fail = (s) => { if (defect === null) defect = `${doc}: ${s}`; };
  const askedOf = (r) => r.tables.length ? r.tables[r.tables.length - 1].row : null;
  const na = askedOf(nat), va = askedOf(veh);
  if (na !== null && va !== null) {
    const k = Object.keys(na).find((n) => !(n in va)) ?? Object.keys(va).find((n) => !(n in na));
    if (k !== undefined) fail(`the two programs ask different statements; first: ${k}`);
    else compared.push(`the ${Object.keys(na).length} statement(s) asked`);
  } else uncompared.push(`the statements asked (${na === null ? "native" : "wasm"} printed no @H table)`);

  if (nat.crash !== null && veh.crash !== null) {
    answered = true;
    if (nat.crash !== veh.crash) fail(`the crashes differ: native ${nat.crash}; wasm ${veh.crash}`);
    else compared.push(`the crash ${nat.crash}`);
  } else if (nat.crash !== null && veh.final !== null) {
    answered = true;
    fail(`native crashed at ${nat.crash} and wasm completed with ${veh.verdict}`);
  } else if (veh.crash !== null && nat.final !== null) {
    answered = true;
    fail(`wasm crashed at ${veh.crash} and native completed with ${nat.verdict}`);
  } else if (nat.crash !== null || veh.crash !== null) {
    const [who, at] = nat.crash !== null ? ["native", nat.crash] : ["wasm", veh.crash];
    uncompared.push(`the crash (${who} crashed at ${at}; the other neither crashed nor completed)`);
  }

  if (nat.final !== null && veh.final !== null) {
    answered = true;
    const k = firstDiffering(nat.final, veh.final);
    if (k !== null) fail(`the final tables differ; first statement: ${k} (native ${+nat.final[k]}, wasm ` +
                         `${+veh.final[k]})`);
    else if (nat.verdict !== veh.verdict) fail(`the verdicts differ: native ${nat.verdict}; wasm ${veh.verdict}`);
    else compared.push(`every final statement's value and the verdict ${nat.verdict}`);
  } else uncompared.push(`the final answers (completed: native ${nat.final !== null}, wasm ${veh.final !== null})`);

  const exact = nat.quantum !== null && nat.quantum === veh.quantum;
  let work;
  if (exact) {
    const at = new Map(veh.tables.filter((t) => t.work !== null).map((t) => [t.work, t.row]));
    let paired = 0;
    for (const t of nat.tables) {
      if (t.work === null || !at.has(t.work)) continue;
      paired++;
      const k = firstDiffering(t.row, at.get(t.work));
      if (k !== null) { fail(`the tables at work ${t.work} differ; first statement: ${k}`); break; }
    }
    compared.push(`${paired} table(s) paired by work total`);
    if (nat.final !== null && veh.final !== null) {
      const w = workRows(doc, nat, veh, ["native", "wasm"]);
      if (w.differing.length)
        fail(`the two hosts ran different schedules or retired different work (native|wasm): ` +
             w.differing.join(" "));
      else compared.push(`${w.rows.length + 1} work row(s), the pick digest ${nat.cold.census.pickDigest} among them`);
    }
    work = `exact (one slice on both hosts: ${nat.quantum}); native ${workText(nat)}; wasm ${workText(veh)}`;
  } else {
    work = `not yet exact: the hosts end their slices at different points (native ${nat.quantum ?? "no @QUANTUM"}; ` +
           `wasm ${veh.quantum ?? "no @QUANTUM"}), so their paths differ and their work is reported, not ` +
           `compared; native ${workText(nat)}; wasm ${workText(veh)}` +
           (nat.work !== null && veh.work !== null && nat.work.terminal && veh.work.terminal
              ? `; at completion they ${nat.work.retired === veh.work.retired ? "are equal"
                                       : `differ by ${veh.work.retired - nat.work.retired} units (wasm - native)`}`
              : ``);
  }
  return { defect, answered, compared, uncompared, work };
}

/* One run of a document through the `qjs_*` ABI: the native engine program's `--abi` entry or the native host
   over the shipped module. `out` is its whole stdout and stderr, `status` and `signal` its termination. The
   ABI streams a partial `@RESULT` at each census, so the run's answer is the last one, and only a run that
   exited 0 completed. */
export function abiReading(out, status, signal, where) {
  let result = null, quantum = null, cold = null, retired = null;
  for (const line of out.split("\n")) {
    if (line.startsWith("@QUANTUM ") && quantum === null) quantum = sliceOf(line.slice(9), where);
    if (!line.startsWith("@RESULT ")) continue;
    result = JSON.parse(line.slice(8));
    if (!result._cold || typeof result._cold !== "object" || !Number.isInteger(result._workRetired))
      throw new Error(`${where}: a result document carries no \`_cold\` census or no integer \`_workRetired\` — ` +
                      `solver/result.c composes both into every result, so the composer and this reader disagree`);
    cold = { census: result._cold, terminal: true };
    retired = result._workRetired;
  }
  const completed = status === 0 && signal === null && result !== null;
  return { result: completed ? result : null, crash: crashIdentity(out, signal), status, signal, quantum,
           cold: completed ? cold : null, retired: completed ? retired : null,
           work: completed ? coldWork(cold, where) : null };
}

/* The comparison of one document's ABI runs on the native engine program and on the native host, in
   compareVehicle's shape. The answers are the result document's fields without a leading underscore (the
   underscored ones are telemetry: times, heap and RAM sizes, digests of the binary); every one is compared
   when both runs completed. The work rows are compared when both hosts announce one slice. */
export function compareAbiRuns(doc, nat, veh) {
  const compared = [], uncompared = [];
  let defect = null, answered = false;
  const fail = (s) => { if (defect === null) defect = `${doc}: ${s}`; };
  const ended = (r) => r.signal ?? `exit ${r.status}`;
  if (nat.result !== null && veh.result !== null) {
    answered = true;
    const keys = Object.keys(nat.result).filter((k) => !k.startsWith("_"));
    const k = keys.find((n) => JSON.stringify(nat.result[n]) !== JSON.stringify(veh.result[n])) ??
              Object.keys(veh.result).find((n) => !n.startsWith("_") && !(n in nat.result));
    if (k !== undefined) fail(`the answers differ; first field: ${k}`);
    else compared.push(`the ${keys.length} answer field(s) of the result document`);
    if (nat.quantum !== null && nat.quantum === veh.quantum) {
      const w = workRows(doc, nat, veh, ["native", "wasm"]);
      if (w.differing.length)
        fail(`the two hosts retired different work (native|wasm): ` + w.differing.join(" "));
      else compared.push(`${w.rows.length + 1} work row(s), the pick digest ${nat.cold.census.pickDigest} among them`);
    } else uncompared.push(`the work (slices: native ${nat.quantum ?? "no @QUANTUM"}; wasm ${veh.quantum ?? "no @QUANTUM"})`);
  } else if (nat.crash !== null && veh.crash !== null) {
    answered = true;
    if (nat.crash !== veh.crash) fail(`the crashes differ: native ${nat.crash}; wasm ${veh.crash}`);
    else compared.push(`the crash ${nat.crash}`);
  } else if (nat.result !== null && veh.crash !== null) {
    answered = true;
    fail(`wasm crashed at ${veh.crash} and native completed`);
  } else if (veh.result !== null && nat.crash !== null) {
    answered = true;
    fail(`native crashed at ${nat.crash} and wasm completed`);
  } else uncompared.push(`the answers (native ${nat.result !== null ? "completed" : "ended " + ended(nat)}; wasm ` +
                         `${veh.result !== null ? "completed" : "ended " + ended(veh)}, neither with a crash identity)`);
  return { defect, answered, compared, uncompared, work: `native ${workText(nat)}; wasm ${workText(veh)}` };
}

/* The node that runs the wasm64 artifact: emsdk's own (its `.emscripten` config's NODE_JS), because the final
   Memory64 encoding needs node 24 (emscripten's tools/feature_matrix.py, MEMORY64 'node': 240000) and the node
   on the path may be older. */
export function emsdkNode(emsdk) {
  const cfg = readFileSync(join(emsdk, ".emscripten"), "utf8").match(/^NODE_JS = '([^']+)'$/m);
  if (!cfg) throw new Error(`${join(emsdk, ".emscripten")} states no NODE_JS, so no node is named that can run ` +
                            `the wasm64 artifact`);
  const node = cfg[1].replace("$CFGDIR", emsdk);
  if (!existsSync(node)) throw new Error(`emsdk's NODE_JS ${node} does not exist`);
  return node;
}

/* ── The lane-facing driver ─────────────────────────────────────────────────────────────────────────── */

function args(argv) {
  const o = { docs: [], cpu: 900, jobs: 2, wasmNode: null };
  for (let i = 0; i < argv.length; i++) {
    const a = argv[i];
    if (a === "--native") o.native = argv[++i];
    else if (a === "--wasm") o.wasm = argv[++i];
    else if (a === "--wasm-node") o.wasmNode = argv[++i];
    else if (a === "--cpu") o.cpu = Number(argv[++i]);
    else if (a === "--jobs") o.jobs = Number(argv[++i]);
    else if (a === "--out") o.out = argv[++i];
    else if (a.startsWith("--")) throw new Error(`vehicle.mjs: unknown flag ${a}`);
    else o.docs.push(a);
  }
  if (!o.native || !o.wasm || !o.out || !o.docs.length || !(o.cpu > 0) || !(o.jobs > 0))
    throw new Error("usage: node engine/vehicle.mjs --native <bin> --wasm <qjs.js> [--wasm-node <node>] " +
                    "[--cpu <s>] [--jobs <n>] --out <dir> <doc>...");
  if (o.wasmNode === null) o.wasmNode = emsdkNode(join(dirname(fileURLToPath(import.meta.url)), ".work", "emsdk"));
  return o;
}

/* One budgeted run through engine/child_run.mjs, as its own process so its CPU is its own reaper's. */
function budgeted(spec) {
  return new Promise((done, fail) => {
    let text = "";
    const c = spawn(process.execPath, [join(dirname(fileURLToPath(import.meta.url)), "child_run.mjs"),
                                       JSON.stringify(spec)], { stdio: ["ignore", "pipe", "inherit"] });
    c.stdout.on("data", (d) => { text += d; });
    c.on("error", fail);
    c.on("close", (code) => code === 0 ? done(JSON.parse(text))
                                       : fail(new Error(`child_run.mjs exited ${code} for ${spec.slug}`)));
  });
}

async function main() {
  const o = args(process.argv.slice(2));
  mkdirSync(o.out, { recursive: true });
  const jobs = [];
  for (const d of o.docs) {
    jobs.push({ doc: d, host: "native", prog: o.native, args: fixtureDocArgs(d) });
    jobs.push({ doc: d, host: "wasm", prog: o.wasmNode, args: [...JSPI_NODE_FLAGS, o.wasm, ...fixtureDocArgs(d)] });
  }
  const runs = new Map();
  let next = 0;
  const worker = async () => {
    for (let i = next++; i < jobs.length; i = next++) {
      const j = jobs[i], log = join(o.out, `${j.doc}.${j.host}.log`);
      const t = await budgeted({ slug: `vehicle-${j.doc}-${j.host}`, prog: j.prog, args: j.args, log,
                                 hardS: o.cpu + 60, softS: o.cpu, deadlockMs: 4 * o.cpu * 1000 });
      runs.set(`${j.doc}.${j.host}`, { t, r: vehicleReading(readFileSync(log, "utf8"), t.signal, log) });
    }
  };
  await Promise.all(Array.from({ length: Math.min(o.jobs, jobs.length) }, worker));
  let defects = 0, unasked = 0;
  for (const d of o.docs) {
    const n = runs.get(`${d}.native`), w = runs.get(`${d}.wasm`);
    const c = compareVehicle(d, n.r, w.r);
    /* stages.mjs's vehicleStage reads the comparison the same way: a pair with neither both crashes nor both
       final tables answered nothing, so it is not an agreement. */
    if (c.defect !== null) defects++;
    else if (!c.answered) unasked++;
    console.log(`[vehicle] ${d}: ${c.defect !== null ? "DEFECT — " + c.defect
                                  : c.answered ? "AGREE"
                                  : "NOT ASKED — neither both crashes nor both final tables exist to compare"}`);
    console.log(`[vehicle]   compared: ${c.compared.join("; ") || "nothing"}`);
    if (c.uncompared.length) console.log(`[vehicle]   not compared: ${c.uncompared.join("; ")}`);
    console.log(`[vehicle]   work: ${c.work}`);
    console.log(`[vehicle]   cpu: native ${n.t.cpuSeconds.toFixed(2)} s (${n.t.signal ?? "exit " + n.t.status}); ` +
                `wasm ${w.t.cpuSeconds.toFixed(2)} s (${w.t.signal ?? "exit " + w.t.status})`);
  }
  console.log(`[vehicle] ${defects} DEFECT(S) and ${unasked} NOT ASKED over ${o.docs.length} document(s)`);
  process.exit(defects || unasked ? 1 : 0);
}

if (process.argv[1] === fileURLToPath(import.meta.url)) await main();
