/* The replay gate: whether a document's features time-travel. One native fixture binary runs each document these ways:
 *   plain    `--doc X`                                    the document as tipwatch runs it
 *   ram      `--doc X --ram-share 1`                      RAM pressure sells flows, and each is rebuilt by replay
 *   park     `--doc X --cold-park <store> --park-at-events <n>`   the frontier parks halfway through the plain run
 *   resume   `--doc X --cold-resume <store> --cold-resume-other-build`   every member replays from its recipe
 *   same     `--doc X --cold-resume <store>`              the build that wrote the store resumes it, a second visit
 *   slice    park and resume as above at `--slice-work 1999`, which moves the answers a recording found paid
 *   points   for a document of POINTS, park and both resumes at each of its places in the plain run
 * A feature whose state is not per flow, or whose step reads something that is not path state (payment timing
 * included), makes a replay diverge from its recording, and the engine's replay DCHECKs name the construct. A
 * document failing a replay mode while plain passes is a time-travel defect; one whose plain run fails is unscored.
 *   node engine/replaygate.mjs --bin <qjs-native-none|reach> --out <dir> [--timeout <s>] [--heavy <heavy.sh>] doc...
 *
 * Exit 0 when every scored document's replay runs pass; 1 otherwise. Each run's log is <out>/<doc>.<mode>.log
 * and the table is <out>/replaygate.md. A document's line says NOT REPLAYED where no mode resumed a parked member. */
import { spawnSync } from "node:child_process";
import { mkdirSync, readFileSync, writeFileSync, rmSync, existsSync, statSync } from "node:fs";
import { dirname, join, resolve } from "node:path";

const argv = process.argv.slice(2);
const opt = (name) => { const i = argv.indexOf(name); if (i < 0) return null; const v = argv[i + 1];
  argv.splice(i, 2); return v; };
const bin = opt("--bin"), out = opt("--out"), timeout = opt("--timeout") ?? "1800", heavy = opt("--heavy");
const docs = argv;
if (!bin || !out || docs.length === 0) {
  console.error("usage: node engine/replaygate.mjs --bin <native fixture binary> --out <dir> [--timeout <s>] " +
                "[--heavy <heavy.sh>] doc...");
  process.exit(2);
}
if (!existsSync(bin)) throw new Error(`[replaygate] no binary at ${bin}`);
mkdirSync(out, { recursive: true });
const cwd = resolve(dirname(bin), "..");
/* The slice mode's work quantum: odd and far from the default, as stages.mjs's slicing twins are. */
const SLICE_WORK = "1999";
/* The documents whose work comes in parts a park can fall between, each with where it is parked besides, in 24ths of the plain
   run's events: a web font asked for, answered, decoded and laid out with; a picture before, within and after its decode. */
const POINTS = { webfont: [1, 2, 3, 4, 6, 9, 15, 18, 21], pngdecode: [1, 2, 4, 8, 12, 16, 20, 23] };

/* One run's verdict: OK needs exit 0 and the mode's own verdict line, which for a cold resume is test_forced's
   `PASS: the residue …` and otherwise the harness's `=> OK`; failing that, the last DCHECK/DFAIL/@WHY line, or the exit
   status, names what stopped it. */
function run(doc, mode, extra) {
  const resumes = extra.includes("--cold-resume");
  const log = join(out, `${doc}.${mode}.log`);
  const cmd = ["timeout", timeout, "nice", "-n", "19", resolve(bin), "--doc", doc, ...extra];
  const full = heavy ? [heavy, ...cmd] : cmd;
  const r = spawnSync(full[0], full.slice(1), { cwd, encoding: "utf8", maxBuffer: 1 << 30 });
  const text = (r.stdout ?? "") + (r.stderr ?? "");
  writeFileSync(log, text);
  const parks = extra.includes("--park-at-events");
  const ok = r.status === 0 && (resumes ? /^PASS: the residue /m : parks ? /^PASS: `[^`]+` parked /m : /=> OK/).test(text);
  /* The wall-clock backstop (exit 124) is a distinct signal: the run neither passed nor failed, so it is reported as
     a timeout and leaves the document unscored for that mode rather than failing it. */
  const timedOut = r.status === 124;
  /* A resumed residue no pick can reach states NOT ASKED (test_forced exits 1): the replay was not exercised,
     so like the backstop it leaves the mode unscored rather than failing it. */
  const notAsked = resumes && /^NOT ASKED/m.test(text);
  /* A row whose premise the mode itself removes (a run that sells nothing, under a RAM share that sells) says NOT
     REACHED; a run whose every failing row says so measured nothing about replay. */
  const failing = (/^FAIL: ([a-z0-9-]+(?:, [a-z0-9-]+)*) /m.exec(text)?.[1] ?? "").split(", ").filter(Boolean);
  const notReached = mode !== "plain" && r.status === 1 && failing.length > 0 && failing.every((n) =>
    text.split("\n").filter((l) => l.startsWith(`@H   ${n} @`)).pop()?.includes(": NOT REACHED: "));
  const stop = text.split("\n").filter((l) => /DCHECK|DFAIL|CHECK failed|@WHY|INCOMPLETE|^FAIL: /.test(l)).pop();
  return { ok, timedOut: timedOut || notAsked || notReached, rc: r.status,
           why: ok ? "" : timedOut ? `timed out at ${timeout} s` : notAsked ? "not asked: no pick reached the residue"
             : notReached ? `not reached: ${failing.join(", ")}`
             : r.status > 128 ? `ended by signal ${r.status - 128}`
             : (stop ?? `exit ${r.status}`).trim().slice(0, 200), log,
           events: Number([...text.matchAll(/^@HEVENTS \{"schedEvents":(\d+)/gm)].pop()?.[1] ?? 0) };
}

/* A request's marks as `@SHOWN` states them, each a rank that rises with what the zone holds against it. */
const RANKS = [["observed", "derived", "forced"], ["unpinned", "pinned"], ["undriven", "driven"]];
function shown(log) {
  const at = new Map();
  for (const [, ...m] of readFileSync(log, "utf8").matchAll(/^@SHOWN (\S+) (\S+) (\S+) (.*)$/gm)) {
    const marks = m.slice(0, 3).map((w, i) => RANKS[i].indexOf(w)), { url } = JSON.parse(m[3]);
    if (marks.includes(-1)) throw new Error(`[replaygate] ${log} states a mark this gate does not know: ${m}`);
    at.set(url, [...(at.get(url) ?? []), marks]);
  }
  return at;
}
/* The request the run `r` made under marks milder than any the runs `before` asked its address under, in words, or
   null, and the count of addresses none of them asked for. A driven request is the tool's act under every other mark, and
   which drives a run reaches before it ends is its order, so two driven ones agree. */
function milder(r, before) {
  const known = new Map();
  let fresh = 0, what = null;
  for (const b of before) for (const [url, marks] of shown(b.log)) known.set(url, [...(known.get(url) ?? []), ...marks]);
  for (const [url, marks] of shown(r.log)) {
    const stated = known.get(url);
    if (!stated) { fresh++; continue; }
    const driven = (s) => s[2] === RANKS[2].indexOf("driven");
    for (const m of marks) if (!stated.some((s) => (driven(s) && driven(m)) || s.every((v, i) => v <= m[i])))
      what ??= `${url} was asked for as ${m.map((v, i) => RANKS[i][v]).join(" ")}`;
  }
  return { what, fresh };
}
/* How far past the plain run's end the uninterrupted run goes on for a request a resumed run made under milder marks:
   the plain run ends where its rows are answered, and the resumed one starts from worlds it had not run on. */
const FURTHER = 8;
/* States on the resumed run `r` a request it made under marks milder than any of the uninterrupted runs' `before`,
   which first go on past their end, twice as far each time. It is no verdict: a schedule reaches some worlds late,
   and that a rebuilt path holds every mark it was parked with is asserted where it runs on (solver/flow.c's
   flow_resume_step_closed). */
function heldToMarks(doc, r, before) {
  if (!r.ok || r.na) return r;
  const events = before[0].events, store = join(out, `${doc}.further.store`);
  let m = milder(r, before);
  for (let far = 2; m.what && far <= FURTHER; far *= 2) {
    rmSync(store, { recursive: true, force: true });
    m = milder(r, [...before, run(doc, "further", ["--cold-park", store, "--park-at-events", String(far * events)])]);
  }
  rmSync(store, { recursive: true, force: true });
  return { ...r, fresh: m.fresh, milder: m.what && `${m.what}, milder than an uninterrupted run of ${FURTHER * events} events` };
}
/* Fails a resume by the writing build that refused a record, or read one back as something else. */
function heldToBytes(r) {
  if (!r.ok || r.na) return r;
  const m = /^@COLDRESUME (\{.*\})$/m.exec(readFileSync(r.log, "utf8"));
  if (!m) return { ...r, ok: false, why: "the resume states no @COLDRESUME" };
  const bad = Object.entries(JSON.parse(m[1])).filter(([k, v]) => /Refused$|Differs?$/.test(k) && v !== 0);
  return bad.length ? { ...r, ok: false, why: bad.map(([k, v]) => `${k} ${v}`).join(", ") } : r;
}

/* The environment a parking run stated, one `api call value` line each beside its store, as a host keeps a residue's
   (solver/env_record.h): the arguments that resume it under that environment. */
function environmentArgs(log, store) {
  const text = readFileSync(log, "utf8"), at = text.lastIndexOf('"environment":[');
  if (at < 0) throw new Error(`[replaygate] ${log} states no environment`);
  const list = text.slice(at + '"environment":'.length);
  const entries = JSON.parse(list.slice(0, list.indexOf("]") + 1));
  writeFileSync(`${store}.environment`, entries.map((e) => `${e.api} ${e.call} ${e.value}\n`).join(""));
  return ["--environment", `${store}.environment`];
}

const rows = [];
let failed = 0;
for (const doc of docs) {
  const store = join(out, `${doc}.store`);
  rmSync(store, { recursive: true, force: true });
  const plain = run(doc, "plain", []);
  const ram = run(doc, "ram", ["--ram-share", "1"]);
  /* Where the parking runs park: the slicing twin takes more events to the same work, so half the plain run's count
     falls earlier in it, which is still mid-run. */
  const at = String(Math.max(1, Math.floor(plain.events / 2)));
  const park = run(doc, "park", ["--cold-park", store, "--park-at-events", at]);
  /* A frontier with no member standing at that event writes no store, or an empty one: the cold half is not exercised there, which
     the table states rather than scoring it. */
  const holds = (f) => existsSync(f) && statSync(f).size > 0;
  const parked = park.ok && holds(store);
  const resumed = (mode, ...extra) =>
    parked ? heldToMarks(doc, run(doc, mode, ["--cold-resume", store, ...extra, ...environmentArgs(park.log, store)]),
                         [plain, park])
    : park.ok ? { ok: true, na: true, rc: null, why: "", log: "" }
    : { ok: false, rc: null, why: "not run: the park failed", log: "" };
  const resume = resumed("resume", "--cold-resume-other-build");
  const same = heldToBytes(resumed("same"));
  const sliceStore = join(out, `${doc}.slice.store`);
  rmSync(sliceStore, { recursive: true, force: true });
  const slicePark = run(doc, "slice-park", ["--slice-work", SLICE_WORK, "--cold-park", sliceStore,
                                             "--park-at-events", at]);
  const slice = slicePark.ok && holds(sliceStore)
    ? run(doc, "slice-resume", ["--slice-work", SLICE_WORK, "--cold-resume", sliceStore, "--cold-resume-other-build",
                                ...environmentArgs(slicePark.log, sliceStore)])
    : slicePark.ok ? { ok: true, na: true, rc: null, why: "", log: "" }
    : { ...slicePark, why: `the park failed: ${slicePark.why}` };
  /* The first place that fails, with what failed there. */
  let points = { ok: true, na: true, rc: null, why: "", log: "" };
  for (const part of POINTS[doc] ?? []) {
    const event = Math.max(1, Math.floor((plain.events * part) / 24)), pointStore = join(out, `${doc}.point.store`);
    rmSync(pointStore, { recursive: true, force: true });
    const parkedAt = run(doc, `point-${part}`, ["--cold-park", pointStore, "--park-at-events", String(event)]);
    const runs = !parkedAt.ok || !holds(pointStore) ? [parkedAt] : [[], ["--cold-resume-other-build"]].map((extra) =>
      run(doc, `point-${part}-${extra.length ? "resume" : "same"}`,
          ["--cold-resume", pointStore, ...extra, ...environmentArgs(parkedAt.log, pointStore)]));
    const bad = runs.find((r) => !r.ok && !r.timedOut);
    if (runs.length > 1 && !bad) points.na = false;
    if (bad) { points = { ...bad, why: `parked at event ${event}: ${bad.why}` }; break; }
  }
  const scored = plain.ok;
  const modes = [ram, park, resume, same, slice, points];
  const pass = modes.every((r) => r.ok || r.timedOut);
  /* What the verdict rests on: a document replayed only where a member was sold and restored or a residue resumed. */
  const replayed = [resume, same, slice].some((r) => r.ok && !r.na);
  if (scored && !pass) failed++;
  rows.push({ doc, scored, pass, plain, ram, park, resume, same, slice, points });
  const v = (r) => (r.na ? "nothing parked" : r.ok ? (r.milder ? `OK, ${r.milder}` : "OK") : r.timedOut ? `unscored (${r.why})` : `FAIL (${r.why})`);
  console.log(`[replaygate] ${doc}: ${!scored ? "UNSCORED, plain " + v(plain) : !pass ? "FAIL" : replayed ? "PASS" : "NOT REPLAYED"}` +
              (scored ? ` — ram ${v(ram)}; park ${v(park)}; resume ${v(resume)}; same ${v(same)}; slice ${v(slice)}` +
                         (POINTS[doc] ? `; points ${v(points)}` : "") : ""));
}

const cell = (r) => (r.na ? "nothing parked" : r.ok ? "OK" : r.timedOut ? `${r.why} (unscored)` : `FAIL: ${r.why.replace(/\|/g, "\\|")}`);
const md = [`# Replay gate`, ``, `Binary: ${resolve(bin)}`, ``,
  `| document | plain | ram-share 1 | cold park | resume, other build | resume, same build | park and resume, slice ${SLICE_WORK} | parked at its other points |`,
  `|---|---|---|---|---|---|---|---|`,
  ...rows.map((r) => `| ${r.doc} | ${cell(r.plain)} | ${cell(r.ram)} | ${cell(r.park)} | ${cell(r.resume)} | ${cell(r.same)} | ` +
                     `${cell(r.slice)} | ${POINTS[r.doc] ? cell(r.points) : ""} |`),
  ``, `${rows.filter((r) => r.scored).length} scored, ${failed} failing a replay; ` +
  `${rows.filter((r) => !r.scored).length} unscored because the plain run fails.`].join("\n");
writeFileSync(join(out, "replaygate.md"), md + "\n");
console.log(`[replaygate] ${rows.length} document(s): ${failed} time-travel failure(s); table ${join(out, "replaygate.md")}`);
process.exit(failed ? 1 : 0);
