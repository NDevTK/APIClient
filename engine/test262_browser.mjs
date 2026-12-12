/* test262 in the browser realm: each file runs as a classic script of one document on the native engine.
 *   node engine/test262_browser.mjs <qjs-native binary> <corpus subdir> [--jobs N] [--log out.jsonl]
 *                                   [--test262 <checkout>] [--cpu <seconds per execution>]
 * engine/test262.mjs links run-test262 from engine/qjs alone, so a surface a browser component installs (Intl,
 * engine/host/browser/core/intl) is absent there. This runner scores it where the product runs it: a document
 * seated through the `--abi` record, on the one scheduler, under forced multi-path execution.
 * Executions follow test262 INTERPRETING.md: an unflagged file runs sloppy and strict, `includes` follow
 * assert.js and sta.js, and an async file's $DONE prints with console.log. A run passes when the end marker was
 * logged and the first @RESULT census after it stands no page error; the run is stopped there, or at the first
 * census that stands a page error, because the frontier's next work is orphan driving of functions the file never
 * called, which is API learning and no part of the file's oracle. test262.conf's [features] skips apply. A page error a forced arm raised
 * (pageErrorsExplored) is reported beside the verdict, never as it. */

import { spawn } from "node:child_process";
import { readFileSync, readdirSync, statSync, writeFileSync, appendFileSync } from "node:fs";
import { join, relative } from "node:path";
import { documentRecord } from "./top_level_facts.mjs";

const args = process.argv.slice(2);
const bin = args[0], sub = args[1];
if (!bin || !sub) throw new Error("usage: node engine/test262_browser.mjs <qjs-native binary> <corpus subdir> " +
                                  "[--jobs N] [--log out.jsonl] [--test262 <checkout>]");
const opt = (name, dflt) => { const i = args.indexOf(name); return i < 0 ? dflt : args[i + 1]; };
const jobs = Number(opt("--jobs", "2"));
const logPath = opt("--log", null);
/* A backstop with its own verdict: a run it ends before the end marker is unscored, never a failure. */
const CPU_BUDGET_S = Number(opt("--cpu", "300"));
const END = "@@T262:END";

const QJS = join(import.meta.dirname, "qjs");
/* The checkout at the gitlink engine/qjs/test262 records; another checkout of that commit may stand in for it. */
const T262 = opt("--test262", join(QJS, "test262"));
const CORPUS = join(T262, "test");
const HARNESS = join(T262, "harness");

/* test262.conf's [features] decisions, read so a skip here is the gate's own. */
const skipFeatures = new Set();
{
  let section = "";
  for (let line of readFileSync(join(QJS, "test262.conf"), "utf8").split(/\r?\n/)) {
    line = line.replace(/#.*$/, "").trim();
    if (!line) continue;
    if (line.startsWith("[")) { section = line.slice(1, -1); continue; }
    const eq = line.indexOf("=");
    if (section === "features" && eq > 0 && /^(skip|no)$/.test(line.slice(eq + 1).trim()))
      skipFeatures.add(line.slice(0, eq).trim());
  }
}

function walk(dir, out) {
  for (const name of readdirSync(dir).sort()) {
    const p = join(dir, name);
    if (statSync(p).isDirectory()) walk(p, out);
    else if (name.endsWith(".js") && !name.includes("_FIXTURE")) out.push(p);
  }
  return out;
}

/* The frontmatter's lists, in either YAML spelling (`key: [a, b]` or one `- a` per line). */
function meta(src) {
  const m = src.match(/\/\*---([\s\S]*?)---\*\//);
  if (!m) throw new Error("a test262 file carries no frontmatter");
  const y = m[1];
  const list = (key) => {
    const inl = y.match(new RegExp("^" + key + ":\\s*\\[(.*)\\]", "m"));
    if (inl) return inl[1].split(",").map((s) => s.trim()).filter(Boolean);
    const blk = y.match(new RegExp("^" + key + ":\\s*\\n((?:\\s+-\\s*.*\\n?)+)", "m"));
    return blk ? blk[1].split("\n").map((s) => s.replace(/^\s*-\s*/, "").trim()).filter(Boolean) : [];
  };
  const neg = y.match(/^negative:\s*\n\s+phase:\s*(\S+)\s*\n\s+type:\s*(\S+)/m) ||
              y.match(/^negative:\s*\n\s+type:\s*(\S+)\s*\n\s+phase:\s*(\S+)/m);
  return { includes: list("includes"), flags: list("flags"), features: list("features"),
           negative: neg ? { phase: /phase:\s*(\S+)/.exec(neg[0])[1], type: /type:\s*(\S+)/.exec(neg[0])[1] } : null };
}

const harnessText = new Map();
const harness = (name) => {
  if (!harnessText.has(name)) harnessText.set(name, readFileSync(join(HARNESS, name), "utf8"));
  return harnessText.get(name);
};

/* The script text of one execution, or a reason it cannot be one classic script of a document. */
function compose(src, m, strict) {
  if (m.flags.includes("module")) return { why: "a module test needs a module script, which this runner does not compose" };
  const parts = [];
  if (strict) parts.push('"use strict";');
  if (!m.flags.includes("raw")) {
    parts.push(harness("assert.js"), harness("sta.js"));
    if (m.flags.includes("async"))
      parts.push("function $DONE(e) { console.log(e ? 'Test262:AsyncTestFailure:' + e : 'Test262:AsyncTestComplete'); }");
    for (const inc of m.includes) parts.push(harness(inc));
  }
  parts.push(src, `;console.log(${JSON.stringify(END)});`);
  const text = parts.join("\n");
  if (/<\/script/i.test(text)) return { why: "the text holds `</script`, which would end the script element early" };
  return { text };
}

/* The document's run, with this runner as its trusted zone. A test document fetches nothing, so the zone owes no
   answers: a `poll` round is paid with `go`, and a `stalled` frontier is told nothing more is coming, as
   a zone's session end tells it. Any other verb is a request this zone does not carry. */
const END_OF_WORK = Buffer.from("this runner's zone serves one document and fetches nothing, so nothing more " +
                                "is coming for a stalled frontier").toString("base64");
function runOne(text) {
  const html = "<!doctype html><meta charset=utf-8><script>\n" + text + "\n</script>\n";
  const rec = documentRecord("https://t262.test/", "t262", "content-type: text/html; charset=utf-8\n", Buffer.from(html));
  return new Promise((resolve) => {
    /* One stream in write order: console.c writes @LOG to stderr unbuffered and the census lines go to stdout
       after it, so only a merged pipe says which @RESULT was composed after the end marker. A zone verb is a
       lowercase word and a tab; any other line that is not an @-record is the engine's own diagnostic text. */
    const child = spawn("/bin/sh", ["-c", `ulimit -t ${CPU_BUDGET_S}; exec "$0" --abi 2>&1`, bin],
                        { stdio: ["pipe", "pipe", "ignore"] });
    const lines = [];
    let held = "", err = "", refused = null, ended = false, result = null;
    child.stdout.on("data", (d) => {
      const parts = (held + d).split("\n");
      held = parts.pop();
      for (const l of parts) {
        lines.push(l);
        const verb = /^[a-z]+\t/.test(l) ? l.split("\t")[0] : null;
        if (l.startsWith("@LOG ") && /"(@@T262:END|Test262:Async[A-Za-z]*)/.test(l)) ended = true;
        /* The verdict's census: the first after the end marker, or the first that stands a page error, which
           decides a negative test and fails any other whether or not the marker would ever be logged. */
        if (l.startsWith("@RESULT ") && result === null && (ended || ownErrors(JSON.parse(l.slice(8))).length))
          { result = l; child.kill("SIGTERM"); }
        if (l.startsWith("@")) continue;
        if (verb === null) err += l + "\n";
        else if (verb === "poll") child.stdin.write("go\n");
        else if (verb === "stalled") child.stdin.write(`decline\t${END_OF_WORK}\ngo\n`);
        else if (refused === null) { refused = l.slice(0, 200); child.stdin.end(); }
      }
    });
    child.stdin.on("error", () => {});
    child.stdin.write(rec + "\n");
    child.on("close", (code, signal) => resolve({ code, signal, lines: held ? [...lines, held] : lines, err, refused,
                                                  result }));
  });
}

/* The page's own errors: `pageErrors` less the messages only a forced arm raised (`pageErrorsExplored`, which
   result.c composes orthogonally to standing, so such a message is in both). A forced arm runs the file on
   values its own run never held, so its throw is evidence about exploration and no part of the file's oracle. */
function ownErrors(res) {
  for (const k of ["pageErrors", "pageErrorsExplored"])
    if (!Array.isArray(res[k])) throw new Error(`the engine's @RESULT carries no \`${k}\` array, which this runner reads`);
  const explored = new Set(res.pageErrorsExplored);
  return res.pageErrors.filter((e) => !explored.has(e));
}

/* The run's asks of unknown input by question: solver/metrics/concolic.def's rows, whose keys this reader takes from
   the document's own `_metricsSchema` so a row the engine adds or renames is read without a list here. */
function concolicAsks(res) {
  if (!res._metricsSchema || !Array.isArray(res._metricsSchema.families))
    throw new Error("the engine's @RESULT carries no `_metricsSchema.families`, which this runner reads");
  const fam = res._metricsSchema.families.find((f) => f.family === "concolic");
  if (!fam) throw new Error("the engine's @RESULT schema declares no `concolic` family (solver/metrics/concolic.def)");
  const asks = {};
  for (const row of fam.rows) {
    if (!Number.isInteger(res[row.key]))
      throw new Error(`the engine's @RESULT carries no integer \`${row.key}\`, which its schema declares`);
    asks[row.key] = res[row.key];
  }
  return asks;
}

function verdict(r, m) {
  const lines = [...r.lines, ...r.err.split("\n")];
  const resLine = r.result || lines.filter((l) => l.startsWith("@RESULT ")).pop();
  const abort = lines.find((l) => l.startsWith("@E "));
  const logged = lines.filter((l) => l.startsWith("@LOG ")).map((l) => JSON.parse(l.slice(5)).args.join(" "));
  const why = lines.find((l) => l.startsWith("@WHY "));
  if (r.refused) return { ok: false, why: "the engine asked for what this zone does not carry: " + r.refused };
  if (abort) return { ok: false, why: "engine abort " + abort.slice(3, 400) };
  if (why) return { ok: false, why: "engine abort " + why.slice(5, 400) };
  if (!r.result && (r.signal === "SIGXCPU" || r.signal === "SIGKILL"))
    return { unscored: `the ${CPU_BUDGET_S} s CPU backstop ended the run before the end marker's census` };
  if (!r.result && (r.signal || r.code !== 0)) return { ok: false, why: `engine exit code=${r.code} signal=${r.signal}` };
  if (!resLine) return { ok: false, why: "no @RESULT" };
  const res = JSON.parse(resLine.slice(8));
  for (const k of ["pageErrors", "pageErrorsExplored", "_switches", "_flows"])
    if (!(k in res)) throw new Error(`the engine's @RESULT carries no \`${k}\`, which this runner reads`);
  const errs = ownErrors(res), explored = res.pageErrorsExplored;
  const engaged = { switches: res._switches, flows: res._flows, explored: explored.length, asks: concolicAsks(res) };
  if (m.negative) {
    const hit = errs.some((e) => e.startsWith(m.negative.type + ":") || e.startsWith(m.negative.type + " "));
    return hit ? { ok: true, engaged } : { ok: false, why: `expected ${m.negative.type}, page errors ${JSON.stringify(errs)}`, engaged };
  }
  if (errs.length) return { ok: false, why: "page error " + errs.join(" | ").slice(0, 400), engaged };
  if (m.flags.includes("async") && !logged.includes("Test262:AsyncTestComplete"))
    return { ok: false, why: "async: " + (logged.find((l) => l.startsWith("Test262:")) || "no $DONE"), engaged };
  if (!logged.includes(END)) return { ok: false, why: "the end marker was not logged", engaged };
  return { ok: true, engaged };
}

const files = sub.endsWith(".js") ? [join(CORPUS, sub)] : walk(join(CORPUS, sub), []);
const work = [];
const tally = { files: files.length, runs: 0, pass: 0, fail: 0, unscored: 0, skipped: 0, notRun: 0, engagedRuns: 0,
                censused: 0, askedRuns: 0 };
/* Runs whose verdict census holds at least one ask of the row's question, by row key. */
const askedBy = {};
const skippedBy = {}, notRunBy = {}, failures = [];
for (const f of files) {
  const src = readFileSync(f, "utf8"), m = meta(src);
  const skip = m.features.find((x) => skipFeatures.has(x));
  if (skip) { tally.skipped++; skippedBy[skip] = (skippedBy[skip] || 0) + 1; continue; }
  const modes = m.flags.includes("onlyStrict") ? [true] : m.flags.includes("noStrict") || m.flags.includes("raw")
              ? [false] : [false, true];
  for (const strict of modes) work.push({ f, src, m, strict });
}
if (logPath) writeFileSync(logPath, "");

let next = 0;
async function lane() {
  while (next < work.length) {
    const w = work[next++];
    const name = relative(CORPUS, w.f) + (w.strict ? " (strict)" : "");
    const c = compose(w.src, w.m, w.strict);
    let v;
    if (c.why) { tally.notRun++; notRunBy[c.why] = (notRunBy[c.why] || 0) + 1; v = { notRun: c.why }; }
    else {
      v = verdict(await runOne(c.text), w.m);
      tally.runs++;
      if (v.unscored) tally.unscored++;
      else if (v.ok) tally.pass++;
      else { tally.fail++; failures.push(name + ": " + v.why); }
      if (v.engaged && v.engaged.switches > 1) tally.engagedRuns++;
      if (v.engaged) {
        tally.censused++;
        const keys = Object.keys(v.engaged.asks);
        for (const k of keys) askedBy[k] = (askedBy[k] || 0) + (v.engaged.asks[k] > 0 ? 1 : 0);
        if (keys.some((k) => v.engaged.asks[k] > 0)) tally.askedRuns++;
      }
    }
    if (logPath) appendFileSync(logPath, JSON.stringify({ name, ...v }) + "\n");
  }
}
await Promise.all(Array.from({ length: jobs }, lane));

console.log(`[test262-browser] ${sub}: ${tally.files} files collected, ${work.length} executions owed`);
console.log(`  ran ${tally.runs}: ${tally.pass} pass, ${tally.fail} fail, ${tally.unscored} unscored at the CPU ` +
            `backstop; ${tally.notRun} not run; ` +
            `${tally.skipped} files skipped by [features]`);
console.log(`  engaged: ${tally.engagedRuns}/${tally.runs} runs whose result census counts more than one flow switch`);
console.log(`  concolic: ${tally.askedRuns}/${tally.censused} runs with a verdict census asked at least one question of ` +
            `unknown input (${tally.runs - tally.censused} of ${tally.runs} runs ended with no verdict census)`);
for (const [k, n] of Object.entries(askedBy).sort()) console.log(`    ${k}: ${n}/${tally.censused} runs`);
for (const [k, n] of Object.entries(skippedBy).sort()) console.log(`  skipped ${n} for feature ${k}`);
for (const [k, n] of Object.entries(notRunBy).sort()) console.log(`  not run ${n}: ${k}`);
/* The failures by reason, an engine abort keyed by its message's head, so one gap reached by many files is one row. */
const reasons = {};
for (const l of failures) {
  const why = l.slice(l.indexOf(": ") + 2);
  const key = why.startsWith("engine abort ") ? why.slice(0, 160) : why.startsWith("page error ") ? "page error" : why;
  reasons[key] = (reasons[key] || 0) + 1;
}
for (const [k, n] of Object.entries(reasons).sort((a, b) => b[1] - a[1])) console.log(`  ${n} failed: ${k}`);
for (const l of failures.sort()) console.log("  FAIL " + l);
process.exit(tally.fail || tally.notRun || tally.unscored ? 1 : 0);
