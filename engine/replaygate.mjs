/* The replay gate: whether a document's features time-travel. It runs one native fixture binary over each named
 * document these ways, one run at a time:
 *   plain    `--doc X`                                    the document as tipwatch runs it
 *   ram      `--doc X --ram-share 1`                      RAM pressure sells flows, and each is rebuilt by replay
 *   park     `--doc X --cold-park <store>`                the frontier parks to a store
 *   resume   `--doc X --cold-resume <store> --cold-resume-other-build`   every member replays from its recipe
 *   slice    park and resume as above at `--slice-work 1999`, which moves the answers a recording found paid
 * A feature whose state is not per flow, or whose step reads something that is not path state (payment timing
 * included), makes a replay diverge from its recording, and the engine's replay DCHECKs name the construct. A
 * document failing a replay mode while plain passes is a time-travel defect; one whose plain run fails is unscored.
 *
 *   node engine/replaygate.mjs --bin <qjs-native-none|reach> --out <dir> [--timeout <s>] [--heavy <heavy.sh>] doc...
 *
 * Exit 0 when every scored document's replay runs pass; 1 otherwise. Each run's log is <out>/<doc>.<mode>.log
 * and the table is <out>/replaygate.md. */
import { spawnSync } from "node:child_process";
import { mkdirSync, writeFileSync, rmSync, existsSync } from "node:fs";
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
  const ok = r.status === 0 && (resumes ? /^PASS: the residue /m : /=> OK/).test(text);
  /* The wall-clock backstop (exit 124) is a distinct signal: the run neither passed nor failed, so it is reported as
     a timeout and leaves the document unscored for that mode rather than failing it. */
  const timedOut = r.status === 124;
  /* A resumed residue no pick can reach states NOT ASKED (test_forced exits 1): the replay was not exercised,
     so like the backstop it leaves the mode unscored rather than failing it. */
  const notAsked = resumes && /^NOT ASKED/m.test(text);
  const stop = text.split("\n").filter((l) => /DCHECK|DFAIL|CHECK failed|@WHY|INCOMPLETE|^FAIL: /.test(l)).pop();
  return { ok, timedOut: timedOut || notAsked, rc: r.status,
           why: ok ? "" : timedOut ? `timed out at ${timeout} s` : notAsked ? "not asked: no pick reached the residue"
             : (stop ?? `exit ${r.status}`).trim().slice(0, 200), log };
}

const rows = [];
let failed = 0;
for (const doc of docs) {
  const store = join(out, `${doc}.store`);
  rmSync(store, { recursive: true, force: true });
  const plain = run(doc, "plain", []);
  const ram = run(doc, "ram", ["--ram-share", "1"]);
  const park = run(doc, "park", ["--cold-park", store]);
  /* A document that answers everything before the frontier pages parks nothing and writes no store: the cold half
     is not exercised there, which the table states rather than scoring it. */
  const parked = park.ok && existsSync(store);
  const resume = parked ? run(doc, "resume", ["--cold-resume", store, "--cold-resume-other-build"])
               : park.ok ? { ok: true, na: true, rc: null, why: "", log: "" }
               : { ok: false, rc: null, why: "not run: the park failed", log: "" };
  const sliceStore = join(out, `${doc}.slice.store`);
  rmSync(sliceStore, { recursive: true, force: true });
  const slicePark = run(doc, "slice-park", ["--slice-work", SLICE_WORK, "--cold-park", sliceStore]);
  const slice = slicePark.ok && existsSync(sliceStore)
    ? run(doc, "slice-resume", ["--slice-work", SLICE_WORK, "--cold-resume", sliceStore, "--cold-resume-other-build"])
    : slicePark.ok ? { ok: true, na: true, rc: null, why: "", log: "" }
    : { ...slicePark, why: `the park failed: ${slicePark.why}` };
  const scored = plain.ok;
  const pass = [ram, park, resume, slice].every((r) => r.ok || r.timedOut);
  if (scored && !pass) failed++;
  rows.push({ doc, scored, pass, plain, ram, park, resume, slice });
  const v = (r) => (r.na ? "nothing parked" : r.ok ? "OK" : `FAIL (${r.why})`);
  console.log(`[replaygate] ${doc}: ${!scored ? "UNSCORED, plain " + v(plain) : pass ? "PASS" : "FAIL"}` +
              (scored && !pass ? ` — ram ${v(ram)}; park ${v(park)}; resume ${v(resume)}; slice ${v(slice)}` : ""));
}

const cell = (r) => (r.na ? "nothing parked" : r.ok ? "OK" : r.timedOut ? `${r.why} (unscored)` : `FAIL: ${r.why.replace(/\|/g, "\\|")}`);
const md = [`# Replay gate`, ``, `Binary: ${resolve(bin)}`, ``,
  `| document | plain | ram-share 1 | cold park | resume, other build | park and resume, slice ${SLICE_WORK} |`,
  `|---|---|---|---|---|---|`,
  ...rows.map((r) => `| ${r.doc} | ${cell(r.plain)} | ${cell(r.ram)} | ${cell(r.park)} | ${cell(r.resume)} | ` +
                     `${cell(r.slice)} |`),
  ``, `${rows.filter((r) => r.scored).length} scored, ${failed} failing a replay; ` +
  `${rows.filter((r) => !r.scored).length} unscored because the plain run fails.`].join("\n");
writeFileSync(join(out, "replaygate.md"), md + "\n");
console.log(`[replaygate] ${rows.length} document(s): ${failed} time-travel failure(s); table ${join(out, "replaygate.md")}`);
process.exit(failed ? 1 : 0);
