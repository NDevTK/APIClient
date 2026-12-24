/* The verdict vocabulary engine/build.mjs and engine/stages.mjs report in: what a non-zero stage is a statement
   about (STAGE_KIND), which host ran it (STAGE_HOST), and the per-stage report each entry point ends with. The
   act (ACT) is the entry point's: a compile's red means there is no artifact, and a stage run's red blocks
   nothing. */
import { revisionLines, revisionMoved } from "../tools/gate_revision.mjs";


/* ── WHAT A NON-ZERO STAGE IS A STATEMENT ABOUT ────────────────────────────────────────────────────────────
   ONE VERDICT WAS SUMMING POPULATIONS THAT TAKE OPPOSITE WORK, WHICH IS THE DEFECT `fieldgate.mjs` FIXED ONE
   LAYER DOWN AND THIS FILE THEN RE-CREATED ONE LAYER UP. That file's own paragraph says it: "I FOUND A DEFECT"
   and "I CANNOT SEE THIS CONSTRUCT" take opposite work and one exit code cannot carry both — so it split them,
   and `report()` below then folded its two verdicts back into a single `BUILD FAILED` beside a budget kill and
   a source census, which is the same collapse with more populations in it.
   MEASURED, ON TWO FROZEN-SNAPSHOT BUILDS AT TWO REVISIONS: every link stage PASS, both contract audits' own
   findings PASS or standing, ZERO `@WHY` in either run — and both ended `BUILD FAILED — smoke test: CPU BUDGET
   SPENT`, because the verdict was the FIRST non-zero stage in push order and a budget kill sits third. A lane
   reading that line cannot tell "my change broke the build" from "the tree is red as usual", which is the one
   question a build verdict exists to answer. AND THE MASKING IS STRUCTURAL RATHER THAN COSMETIC: `smoke test`
   is pushed ahead of `two-instance ABI drive`, `browser-process layer` and both audits, so an ABORT in any of
   those four — code 3, a DCHECK naming an invariant to fix or a capability to build — is not named in the one
   line a reader sees, on every build where the smoke spends its budget. Both measured builds were that build.
   THE AXIS IS WHAT THE VERDICT IS A STATEMENT ABOUT, WHICH IS THE ONE THING THIS FILE CAN ESTABLISH. It is not
   "regression versus known gap": that is a claim about a TREND, a trend needs two runs, and this build holds no
   baseline and must not grow one — a stored expected count is the change detector §Testing bans twice, and the
   IDL audit's own closing line ("There is no baseline to update: the count IS the gap") is correct and stands.
   So the four categories below say where they send a reader and NOTHING about whether a count moved:
     DEFECT   — this build's own programs or declarations disagree, or a run ABORTED at an assertion. A fact
                about the revision, and the stage names what to fix or build.
     NOT ASKED— the stage never put its question (an upstream stage did not produce its subject, the child
                refused to measure, the budget would not install). A HOLE IN THE REPORT and not a verdict:
                §Testing's excluded test, which must never read like a stage that asked and liked the answer.
     CENSUS   — a stage that read the SOURCES and reported N finding categories. A fact about the revision, and
                a COUNT: its magnitude is a work queue, only a MOVE is news, and no run of this file can see a
                move. Said in those words rather than implied.
     TERMINAL — the run ended on its CPU budget or the deadlock backstop: a statement about this run and
                this interleaving, never about the revision, and the stage's own verdict says so.
   THE RANK IS WHAT A READER SHOULD OPEN FIRST and nothing else. DEFECT above NOT ASKED because a hole is
   usually the CONSEQUENCE of one; NOT ASKED above CENSUS because a question nobody asked outranks a count
   everybody has; CENSUS above TERMINAL because a census is about the tree and a budget kill is not. Within one
   rank the FIRST stage in push order decides, which is exactly the tie-break `report()` has always used.
   NOTHING HERE IS FORGIVEN AND NO CATEGORY EXITS 0 — see `report()`. */
export const STAGE_KIND = {
  DEFECT:    { rank: 0, tag: "DEFECT" },
  NOT_ASKED: { rank: 1, tag: "NOT ASKED" },
  CENSUS:    { rank: 2, tag: "CENSUS" },
  TERMINAL:  { rank: 3, tag: "TERMINAL" },
};

/* ── WHICH HOST A STAGE RAN ON, AND WHICH HOST'S RUN THIS BUILD TAKES ITS VERDICT FROM ────────────────────
   CLAUDE.md §Testing: "the run whose verdict decides the build is the one whose cooperative SLICE is
   denominated in CPU", and the vehicle's run is "a second stage answering a different question - whether the
   thing that SHIPS behaves like the thing that was MEASURED. Where the two disagree, the disagreement is a
   finding about the VEHICLE, reported as one, never averaged into the verdict and never used to overturn it."
   Until this existed every engine run in this build was the vehicle's, so the one reading §Testing says may
   NOT decide a verdict was the only reading that ever did.
   THE OBJECT THIS SEPARATES IS THE ENGINE'S SLICE AND NOT THE RUN BUDGET, and conflating those two has
   already cost a brief. The RUN BUDGET is `RLIMIT_CPU` and the kernel's SIGXCPU, installed by CPU_BUDGET_SH
   around EVERY child this file spawns on BOTH hosts - identical here, and therefore not the discriminator.
   The ENGINE'S OWN cooperative SLICE (solver/quantum.h) is engine work on both hosts too, since a host turn
   ends no slice (solver/quantum.h's quantum_step_turn_point). solver/quantum.c states it per run on its `@QUANTUM`
   line, `quantumDenomination` parses it, and `runDependenceText` already marks every verdict with it. What
   was missing was the word for WHOSE RUN the row was - and a host tag is NOT a second denomination claim
   beside the slice: the denomination stays the engine's own word for itself, read off the artifact, and this
   says only who ran.
   FOUR VALUES, BECAUSE "not the vehicle" IS NOT ONE CLAIM. A source census spawns no engine at all, so it has
   no slice to be denominated and its finding is about the REVISION on every host. The emcc compile and link,
   and the JS host layers driven over the artifact they produce, are the vehicle's OWN MACHINERY - nothing
   else in this tree asks their question, so there is no second reading for them to disagree with, and
   excusing them from the verdict would be §Testing's excluded test wearing a vehicle finding's clothes. Only
   a run with a NATIVE COUNTERPART IN THE SAME REPORT is VEHICLE, which is what stops this becoming a place to
   put an inconvenient red: `report()` refuses a VEHICLE stage that has no native run beside it.
   IT IS STATED BY THE SITE THAT CHOSE THE PROGRAM AND NOWHERE ELSE. `runChild` is handed a path and cannot
   know what host it names; the push site chose it, so the push site is the only place the fact exists - the
   same rule this project states for every invariant whose subject is absent from the site that relies on it.
   `report()` REFUSES a stage that states none rather than guessing, because an unstated host would land in
   whichever population a default picked and read as a deliberate answer. */
export const STAGE_HOST = {
  /* THE VERDICT HOST - a work slice, a real fork(), and the sanitizers §Architecture prescribes by name and
     which wasm32 cannot run. */
  NATIVE:  { tag: "native",  vehicle: false },
  /* THE VEHICLE'S OWN MACHINERY - the emcc compile and link, and the JS layers driven over what they produce.
     A fact about the revision: if it does not build, or its host layer refuses, nothing ships. IT DECIDES. */
  WASM:    { tag: "wasm",    vehicle: false },
  /* A VEHICLE RUN THAT HAS A NATIVE COUNTERPART IN THIS SAME REPORT. It RUNS - deleting it would be measuring
     a program nobody ships, which §Testing names as the inverted failure - and it DECIDES NOTHING. */
  VEHICLE: { tag: "vehicle", vehicle: true  },
  /* A READER OF THE SOURCES. No engine, no slice, no denomination; a finding about the revision. */
  SOURCE:  { tag: "source",  vehicle: false },
  /* A COMPARISON OF ONE DOCUMENT'S NATIVE RUN WITH ITS WASM RUN (`vehicleStage`); a finding about the revision. */
  PAIR:    { tag: "native+wasm", vehicle: false },
};
/* THE HOST IS ATTACHED WHERE THE PROGRAM WAS CHOSEN, AND A NEW OBJECT IS RETURNED RATHER THAN THE STAGE
   MUTATED: a host written into a stage after the fact is a fact that arrives late, and a stage whose host
   CHANGED is worse than one that never stated it. Every field the producer wrote is carried across -
   `captured` and `signal` included, which are what `vehicleStage` reads. */
export function onHost(stage, host) {
  if (!host || typeof host.tag !== "string" || typeof host.vehicle !== "boolean")
    throw new Error(`[report] a stage was pushed with ${JSON.stringify(host)} where a STAGE_HOST belongs. ` +
                    `Every stage states which host it ran on, because this build's verdict is the NATIVE ` +
                    `host's and a vehicle run's reading may not be summed into it.`);
  return Object.assign({}, stage, { host });
}

/* A STAGE THAT CANNOT RUN IS REPORTED AS SKIPPED WITH ITS REASON, AND IT CARRIES A NON-ZERO CODE. Absorbing it
   into a pass is the excluded test again — a run that did not ask the question must never read like one that
   asked and liked the answer. The code is non-zero BY CONSTRUCTION rather than by the argument that whatever
   caused the skip already failed: that argument is true today and is exactly the kind of thing a later edit
   makes quietly false. */
export function skipped(label, why) {
  console.error(`[stage] ${label} SKIPPED — ${why}`);
  /* NOT ASKED AND NOT A DEFECT, WHICH IS THE WHOLE POINT OF KEEPING IT NON-ZERO. A skip is a HOLE in the
     report — the question was never put — and it is usually the CONSEQUENCE of a stage in front of it, which
     is why DEFECT outranks it: the reader is sent to the cause and not to the casualty. */
  return { label, verdict: "SKIPPED (" + why + ")", code: 1, kind: STAGE_KIND.NOT_ASKED };
}

/* The two acts a report ends. `tag` prefixes every line it prints and `noun` names its verdict. `blocks` is what a
   red entitles: a compile's stages decide whether an artifact exists, so their red blocks it; a stage run's
   stages run or audit what is installed and produce nothing, so their red blocks no compile, edit, commit or
   push and is carried as a work queue whose target is zero. */
export const ACT = {
  COMPILE: { tag: "build",  noun: "BUILD",  blocks: true },
  STAGES:  { tag: "stages", noun: "STAGES", blocks: false },
};
/* PER STAGE, IN ONE REPORT — §Testing: a gate reports PER AREA, never one number in which one area drowns the
   rest. Every stage this run reached is named with its own verdict, so "the smoke failed" and "the two-instance
   drive was never asked" can never again be the same line.
   THE EXIT CODE WAS THE FIRST NON-ZERO IN STAGE ORDER AND IS NOW THE DECIDING STAGE'S OWN CODE, the deciding
   stage being the worst STAGE_KIND present and, within one kind, the first in stage order. That is the same
   integer each single-stage target exited with before — the vocabulary is untouched — taken from the stage
   whose category a reader must open first rather than from whichever happened to be pushed earliest. The
   argument the old rule rested on ("push order already keeps a program that did not build ahead of a
   source-scan finding") is TRUE and is now carried by the RANK instead of by the list, which is what makes it
   survive a stage being pushed somewhere else. */

/* `findings` IS A REQUIRED ARGUMENT AND AN EMPTY ARRAY IS A POSITIVE STATEMENT. It carries the lines that are
   NOT stages - the per-host fixture row sums today - and it is required rather than
   defaulted for the reason every other required argument in this file is: `undefined` from a caller that
   stopped passing it and `[]` from a build that had nothing to say must never render the same. */
export function report(stages, findings, act, revision, sources) {
  if (!Array.isArray(findings))
    throw new Error(`[report] report() was handed ${JSON.stringify(findings)} where its list of non-stage ` +
                    `finding lines belongs. A build with nothing to report passes an EMPTY array; a caller ` +
                    `that passes nothing at all is a caller that has stopped stating it.`);
  /* The act, the revision record the entry point took at its start (gate_revision.mjs's gateRevision), and the
     host sources a stage run froze its contracts from ({ moved, read }, or null for a compile, which froze
     none) are each stated by the caller, because none has a default that is true of both entry points. */
  if (!Object.values(ACT).includes(act))
    throw new Error(`[report] report() was handed the act ${JSON.stringify(act)}; it is ACT.COMPILE or ACT.STAGES`);
  if (!revision || typeof revision.head !== "string" || !Array.isArray(revision.cone))
    throw new Error(`[report] report() was handed ${JSON.stringify(revision)} where a gateRevision record belongs`);
  if (sources !== null && !(Array.isArray(sources.moved) && Number.isInteger(sources.read)))
    throw new Error(`[report] report() was handed the sources ${JSON.stringify(sources)}; they are null or ` +
                    `{ moved: [paths], read: count }`);
  const tag = "[" + act.tag + "]";
  const w = Math.max(...stages.map((s) => s.label.length));
  /* BEFORE THE STAGE TABLE, because the tail is what gets pasted and the revision is what the table is about.
     Printed on the failing path as well as the passing one: a stage that ABORTED is the result most likely to
     be quoted at another agent, and "which tree aborted" is the whole of what they need. */
  for (const l of revisionLines(revision)) console.log(l);
  const moved = revisionMoved(revision);
  /* A POSITIVE STATEMENT EITHER WAY. The sources that were COMPILED are not necessarily the sources on disk
     now, and a reader who runs `git show` after this build would be reading a different program. Saying "did
     not move" is what makes the silence readable as an answer rather than as a question nobody asked. */
  /* What a moved tree reaches depends on the act. A compile read its sources over minutes, so a tree that moved
     under it compiled bytes no revision describes. A stage run runs artifacts that are immutable once linked, and
     code changes continue while it runs by design, so movement reaches only its SOURCE-hosted stages, which
     audit the tree as they read it. */
  const treeAudits = act === ACT.STAGES
    /* READ OFF THE TAG AND NOT BY IDENTITY, for the reason the vehicle filter two screens down reads
       `s.host.vehicle`: `onHost` validates the SHAPE of a host and not its address, so a stage pushed with a
       structurally-valid host that is not the very object in `STAGE_HOST` is legitimate and an identity test
       would silently drop it from this list — which is the direction that makes a moved tree look like it
       reached nothing. */
    ? stages.filter((s) => s.host.tag === STAGE_HOST.SOURCE.tag).map((s) => s.label)
    : [];
  if (moved && act === ACT.STAGES)
    console.log("[rev] THE TREE MOVED UNDER THIS STAGE RUN, WHICH IS EXPECTED AND IS NOT A DEFECT — " + moved +
                ". A stage run is a MOMENT-IN-TIME reading and code changes continue during it, which is why " +
                "nobody waits on one. Every stage that runs a program ran an artifact whose stamp the lines " +
                "above name, and an artifact is immutable once linked, so its verdict is quotable against that " +
                "build whatever the tree did afterwards." +
                (treeAudits.length
                  ? " WHAT THE MOVEMENT DOES REACH is the stage(s) that AUDIT THE TREE rather than run the " +
                    "artifact — " + treeAudits.join(", ") + " — whose counts are about the sources as they " +
                    "were read and therefore about no single revision. Re-run those from a frozen snapshot if " +
                    "you mean to quote them."
                  : " No stage here audits the tree, so nothing in this report is about the sources " +
                    "that moved."));
  else if (moved) console.error("[rev] THE TREE MOVED UNDER THIS BUILD — " + moved + ". The stages below " +
                           "measured the sources as they were read, which no revision now describes.");
  else console.log("[rev] the tree did not move under this " + (act.blocks ? "build" : "stage run"));
  /* And by content, over the host sources a stage run derived its contracts from: `revisionMoved` compares HEAD
     and porcelain, and porcelain does not change when an already-dirty file is edited again, which is the state
     of every lane landing a diff. A compile derives no contracts and passes null. */
  if (sources !== null && sources.moved.length)
    console.error("[rev] AND THE HOST SOURCES THIS BUILD DERIVED ITS CONTRACTS FROM MOVED BY CONTENT — " +
                  sources.moved.join(", ") + ". The field sets the readings below are checked against were taken at " +
                  "the revision this block names, and the artifact may have been compiled from other bytes: a " +
                  "census that disagrees with its composer is that movement before it is a defect.");
  else if (sources !== null && sources.read)
    console.log("[rev] the " + sources.read + " host source(s) this run's contracts were derived from " +
                "are byte-identical to what it read at that revision");
  /* RESIDUAL: this answers BY CONTENT over the files this build's contracts were derived from, which is six of
     them, and NOT over the cone. `revisionMoved` remains the only statement about the rest of engine/host and
     it compares porcelain, so a content edit to an ALREADY-DIRTY source that no `sourceFact` reads is invisible
     to both lines: this one never froze it, and that one sees the same ` M path` at both ends. WHAT THE NEXT
     DIFF BUILDS: the content comparison in gate_revision.mjs, over its own cone, so the movement question is
     answered once and by content rather than twice and by two different instruments — which is a real cost
     decision and not a tidy-up, because the cone is 916 tracked C and H files and 41 MB, and a digest walk at
     both ends of every build is a price this file has not been asked to pay. HOW ITS ABSENCE SHOWS: a build
     whose cone was dirty at its start, whose engine/host sources were edited under it, and whose failing
     reading does not involve one of the frozen six, prints `the tree did not move under this build` beside a
     verdict about a program that no revision describes. */
  console.log(tag + " ── stages ──");
  /* THE KIND IS IN THE ROW, WHICH IS THE LINE A READER ACTUALLY SEES PER STAGE. Both audits already band their
     own populations apart in their own bodies and it did not help while this table printed one undifferentiated
     column of verdicts above one undifferentiated `BUILD FAILED`; banding in the body is only useful if the
     summary carries the band. Padded to a fixed width so the column is scannable rather than a word buried in
     a sentence — the verdicts are long and the tag is the part that must survive a paste. */
  /* THE TAG IS KEYED ON THE CODE AND NOT ON THE KIND, and the difference is a defect this table had for the
     length of one scratch run: `s.kind ? s.kind.tag : "PASS"` renders a stage that FAILED with no kind as
     PASS, in the one line a reader actually sees, and the refusal below fires only after the rows are out. A
     consumer defaulting a producer's absent field into a plausible datum is the defect this file is largely
     about, and the plausible datum available here is the word PASS. The code is the authority on whether a
     stage passed; the kind is the authority only on what a non-zero one is a statement about, and where it is
     missing the row says UNRANKED rather than inventing a category or borrowing a green one. */
  const tagw = Math.max("UNRANKED".length, ...Object.values(STAGE_KIND).map((k) => k.tag.length));
  const tagOf = (s) => s.code === 0 ? "PASS" : (s.kind && s.kind.tag) || "UNRANKED";
  /* THE HOST IS A COLUMN AND NOT A WORD INSIDE THE VERDICT, on exactly the argument the KIND column rests on:
     this row is what gets pasted, quoted and dispatched on, and "which host said this" is the fact §Testing
     makes every number in the row conditional on. The DENOMINATION is already in the row - `runDependenceText`
     appends `[ONE INTERLEAVING (<measure>-denominated N ms slice) ...]` to every run verdict - so what this
     adds is the half that was missing, and the two are read together.
     AN UNSTATED HOST RENDERS AS `UNSTATED` AND THE REPORT REFUSES AFTER THE ROWS ARE OUT, which is the same
     shape (and the same reason) as `UNRANKED` above it: the plausible datum available here is a real host
     name, so inventing one would put a stage in a population nobody chose for it, and a throw BEFORE the rows
     would be a door in front of the one thing a reader actually needs. */
  const hostOf = (s) => (s.host && typeof s.host.vehicle === "boolean") ? s.host : null;
  const hostw = Math.max("UNSTATED".length, ...Object.values(STAGE_HOST).map((h) => h.tag.length));
  for (const s of stages)
    console.log(tag + "   " + s.label.padEnd(w) + "  [" + tagOf(s).padEnd(tagw) + "]  " +
                (hostOf(s) ? hostOf(s).tag : "UNSTATED").padEnd(hostw) + "  " + s.verdict);
  const unstated = stages.filter((s) => hostOf(s) === null);
  if (unstated.length)
    throw new Error(`[report] ${unstated.length} stage(s) state no STAGE_HOST: ` +
                    `${unstated.map((s) => JSON.stringify(s.label)).join(", ")}. This build's verdict is the ` +
                    `NATIVE host's and a vehicle run's reading may not be summed into it, so a stage that ` +
                    `does not say which host it ran on cannot be placed in either population - and this ` +
                    `report will not pick one for it. Wrap the push in \`onHost(..., STAGE_HOST.X)\`.`);
  /* THE COUNTS ARE A PARTITION AND THE PARTITION IS THE CONTRACT — the same shape `coldFields` states one
     screen up, and for the same reason: replacing one ambiguous number with several is only an improvement if
     something says the several are the whole of it. A category count is a SHARE of the stage list, and
     §Testing's rule for a share is that its containment is asserted where both are in one hand — which is
     here, and nowhere else, because this is the only point at which the categories and the list they are
     drawn from exist together.
     IT IS NOT AN ASSERT WHOSE TWO SIDES CANNOT DISAGREE, which is the failure that would make it a comment
     with a pipeline in it. Three constructible states of THIS program break it and every one is a producer
     defect: a non-zero stage with no kind (counted in nothing, sum SHORT); a PASSING stage carrying a kind
     (counted twice, sum LONG); a producer handing in a bespoke object that is not one of the four (counted in
     nothing again). The first was already refused separately and this subsumes it; the second was not refused
     by anything and is the state a later edit most easily creates, since adding a kind to a pass arm looks
     like tidying.
     WHAT IS EMITTED AND NOT ASSERTED IS A CATEGORY BEING EMPTY. A build with no source-scan stage at all is
     the `native` target and is legitimate, so demanding a non-zero CENSUS would assert a fact about which
     stages this file happens to run rather than about the partition — and a structurally-zero row is printed
     as 0 for the reason the clean day is printed at all: a line that appears only on the bad day is one nobody
     learns to look for.
     IT REFUSES AFTER THE ROWS ARE OUT. The rows are what a reader needs and this is the last thing in the
     run — there is no stage left for it to be a door in front of, which is the only reason a throw is
     admissible here at all. */
  /* A FUNCTION OF A LIST RATHER THAN OF `stages`, BECAUSE THERE ARE NOW TWO LISTS AND THEY MUST NOT BE ADDED.
     The partition assertion below is still over the WHOLE list - it is a check on the PRODUCERS, and a
     producer defect is one whichever population its stage lands in - while the two censuses printed after it
     are over the verdict population and the vehicle population separately. One spelling of the count, three
     callers, so no two of them can state different numbers for one list. */
  const censusOf = (list) => {
    const n = (k) => list.filter((s) => s.kind === k).length;
    return { DEFECT: n(STAGE_KIND.DEFECT), "NOT ASKED": n(STAGE_KIND.NOT_ASKED),
             CENSUS: n(STAGE_KIND.CENSUS), TERMINAL: n(STAGE_KIND.TERMINAL),
                 /* PASS IS A FACT ABOUT THE CODE ALONE, AND THE FIRST SPELLING OF IT MADE THIS ASSERTION
                    VACUOUS FOR THE ONE STATE IT NAMES. It read `s.code === 0 && !s.kind`, which EXCLUDES a
                    passing stage that carries a kind from the PASS count and leaves it counted exactly once
                    in its category — so the sum still reached the list length and the check passed while the
                    paragraph above claimed it caught precisely that. Measured, on a scratch copy of this
                    function: a `{code: 0, kind: CENSUS}` stage produced `BUILD FAILED … deciding stage: a
                    tidied pass [CENSUS] — PASS` AND EXITED 0. A verdict that says FAILED and exits 0 is the
                    worst outcome this file can produce, and the assertion written to prevent it was the thing
                    that let it through — an assert whose two sides had been quietly taught to agree.
                    Spelled on the code alone, that stage is counted twice and the sum runs LONG. */
             PASS: list.filter((s) => s.code === 0).length };
  };
  const whole = censusOf(stages);
  const summed = Object.values(whole).reduce((a, b) => a + b, 0);
  if (summed !== stages.length) {
    const wrong = stages.filter((s) => (s.code === 0) !== (s.kind === null || s.kind === undefined) ||
                                       (s.kind && !Object.values(STAGE_KIND).includes(s.kind)));
    throw new Error(`[report] the stage categories sum to ${summed} over ${stages.length} stage(s), so they ` +
                    `are not a partition of the list and no count in the verdict below is a share of ` +
                    `anything: ${wrong.map((s) => `${s.label} (code ${s.code}, kind ` +
                    `${s.kind ? JSON.stringify(s.kind.tag) : "absent"})`).join("; ") || "no single row " +
                    `explains it, so read the whole list`}. Every stage either PASSES with no kind or carries ` +
                    `exactly one STAGE_KIND saying what its verdict is a statement about; this report will ` +
                    `not pick a category for a producer that states none, and will not count one twice.`);
  }
  /* THE COUNTS AND THE DENOMINATOR ON ONE LINE, ON EVERY RUN INCLUDING THE CLEAN DAY — §Testing, and the
     direction it is actually about: a total that FALLS reads as accuracy and nobody scrutinises it, so the
     population it is drawn from is printed beside it whether or not anything is wrong. Composed from the same
     `part` the assertion above is over, so the sentence and the check can never state different numbers for
     one list. */
  /* THE TWO POPULATIONS, AND THE PARTITION BETWEEN THEM IS A BOOLEAN AND THEREFORE NOT ASSERTED. `vehicle`
     is true or it is false, so "these two lists are the whole of the stage list" is a statement no state of
     this program can break - and an assert whose two sides cannot disagree is a comment with a pipeline in
     it. What CAN break is the thing asserted directly below. */
  const vehicle = stages.filter((s) => s.host.vehicle);
  const deciding = stages.filter((s) => !s.host.vehicle);
  /* A VEHICLE STAGE WITH NO NATIVE RUN BESIDE IT IS A STAGE EXCUSED FROM DECIDING WITH NOTHING TO COMPARE IT
     AGAINST, which is the one way this whole mechanism could become a place to put an inconvenient red. The
     VEHICLE population exists because a second reading of the SAME question exists on the verdict host; with
     no native run in the report there is no second reading, the vehicle's is all there is, and it must
     therefore decide. The push site is where that choice is made and this is where it is checked. */
  if (vehicle.length && !deciding.some((s) => s.host === STAGE_HOST.NATIVE && "captured" in s))
    throw new Error(`[report] ${vehicle.length} stage(s) are marked VEHICLE - ` +
                    `${vehicle.map((s) => JSON.stringify(s.label)).join(", ")} - and no NATIVE run produced ` +
                    `output in this same report. A vehicle run is excused from the verdict because the same ` +
                    `question was also asked on the host whose slice no wall clock ends; with no native run ` +
                    `there is no second reading, so the vehicle's is the only one and it must decide. Push it ` +
                    `as STAGE_HOST.WASM when the native program did not run.`);
  const part = censusOf(deciding);
  const vpart = censusOf(vehicle);
  const censusText = (p, list) => `${p.DEFECT} DEFECT, ${p["NOT ASKED"]} NOT ASKED, ${p.CENSUS} CENSUS, ` +
                                  `${p.TERMINAL} TERMINAL of ${list.length} stage(s) — ${p.PASS} PASS`;
  const census = censusText(part, deciding);
  const decidedBy = [...new Set(deciding.map((s) => s.host.tag))].join(" + ") || "no host at all";
  /* THE VERDICT IS THE WORST CATEGORY PRESENT AND NOT THE FIRST ROW IN THE LIST. Push order was the whole
     ranking and it is a fact about how this file is written rather than about what happened: `smoke test` sits
     ahead of the two-instance drive, the browser-process layer and both audits, so on every build where the
     smoke spends its budget — which is both of the frozen-snapshot builds this was measured on — a DEFECT in
     any of those four could not appear in this line. Within one category push order still decides, which keeps
     the old tie-break exactly where it was and keeps a program that did not build ahead of one that did. */
  const rank = [STAGE_KIND.DEFECT, STAGE_KIND.NOT_ASKED, STAGE_KIND.CENSUS, STAGE_KIND.TERMINAL];
  const bad = rank.map((k) => deciding.find((s) => s.kind === k)).find(Boolean);
  /* THE VEHICLE'S OWN LINE, ON EVERY OUTCOME INCLUDING THE CLEAN DAY, AND SUMMED INTO NOTHING. It carries its
     own census of its own population, so the two totals can never be read as one; it names its worst stage
     where it has one; and it says in the line that it decides nothing, because a count printed beside a
     verdict is read as part of it unless something says otherwise. Printed on the clean day for the reason
     every other census here is: a line that appears only on the bad day is one nobody learns to look for. */
  const vbad = rank.map((k) => vehicle.find((s) => s.kind === k)).find(Boolean);
  if (vehicle.length)
    console.log(vbad
      ? `${tag} VEHICLE — ${censusText(vpart, vehicle)}; worst: ${vbad.label} [${vbad.kind.tag}] — ` +
        `${vbad.verdict}\n${tag}   not summed into the verdict: the vehicle is the shipped program measured ` +
        `on another host; its disagreement with the native run is the \`vehicle (<document>)\` stages', ` +
        `which do decide.`
      : `${tag} VEHICLE — ${censusText(vpart, vehicle)}. It is summed into no verdict either way.`);
  /* AND THE LINES THAT ARE NOT STAGES AT ALL. They decide nothing and are counted in nothing; they are here
     rather than at their own push site because what a reader pastes is the tail of this run. */
  for (const l of findings) console.log(l);
  if (!bad) {
    console.log(`${tag} ${act.noun} CLEAN — ${census} [verdict from the ${decidedBy} stage(s)` +
                `${vehicle.length ? "; " + vehicle.length + " vehicle stage(s) decided nothing" : ""}]`);
    process.exit(0);
  }
  /* WHAT THE DECIDING CATEGORY MEANS, IN THE LINE, because the tag alone is a word and the reader's next act
     is what this is for. Four sentences, one per category, and the one printed is the one that was reached. */
  const says = {
    [STAGE_KIND.DEFECT.tag]:
      "a DEFECT decided this verdict: this build's own programs or declarations disagree, or a run aborted at " +
      "an assertion. That is a fact about the revision and the stage above names what to fix or to build.",
    [STAGE_KIND.NOT_ASKED.tag]:
      "NO DEFECT IN THIS BUILD. What decided the verdict is a stage that never put its question — a hole in " +
      "the report rather than a finding, and usually the consequence of the stage in front of it.",
    [STAGE_KIND.CENSUS.tag]:
      "NO DEFECT IN THIS BUILD. What decided the verdict is a source census: a COUNT of finding categories, " +
      "whose magnitude is a work queue and whose only news is a MOVE. THIS BUILD CANNOT SEE A MOVE — it holds " +
      "no baseline and must not grow one — so read the stage's own body for the categories and compare two " +
      "runs yourself if you want the trend. A count is not a regression and this line does not claim one.",
    [STAGE_KIND.TERMINAL.tag]:
      "NO DEFECT IN THIS BUILD. What decided the verdict is a TERMINAL EVENT — a run that ended on its CPU " +
      "budget, on the deadlock backstop, or on a gate's own watchdog cutting its child short, which §Testing " +
      "makes a statement about THIS RUN and this interleaving and never about the revision. A repeat is what " +
      "addresses it; a diff is not. AND A REPEAT ON A QUIET BOX, because every one of the three is a function " +
      "of how much of this machine the run got: the stage above carries the load average it fired at, and a " +
      "verdict taken under load is one §Testing says may only ever be read as the run doing LESS.",
  }[bad.kind.tag];
  /* What this verdict entitles is a different question from what decided it, and it is the act's: a compile's
     red means there is no program to install, drive or publish; a stage run's red is a statement about what the
     program does. The exit code is the deciding stage's own either way, so `$?` keeps one vocabulary and this
     line says which of the two a reader holds. */
  const stops = act.blocks
      ? "THIS BLOCKS THE ARTIFACT. The deciding stage is a COMPILE OR A LINK, so there is no program to " +
        "install, to drive or to publish, and the next act is to fix the tree rather than to carry on."
      : "THIS BLOCKS NOTHING. The deciding stage RUNS or AUDITS and produces no artifact, so it is a " +
        "statement about what the program DOES and not about whether there is one. " +
        "A stage run is up to HALF AN HOUR, so it may not stand in front of the next compile or the next " +
        "edit — a red here is an ACCEPTED RISK TAKEN FOR PROGRESS, carried as a work queue, with error-free " +
        "as the standing target and not as a precondition. Build, change code, commit and push; drain this.";
  /* EVERY CATEGORY KEEPS THE DECIDING STAGE'S OWN NON-ZERO CODE, AND NOT ONE OF THEM EXITS 0. Softening the
     census to a pass is choosing a green result over the forcing function — the count IS the gap and the gap
     is the queue — and softening a terminal event would hide that a run did not finish. What changes is WHICH
     stage's code is handed out, never that a non-zero one is: the code is the same integer that stage would
     have exited with had it been run alone, so a caller reading `$?` gets the same vocabulary it always got
     and gets it from the most consequential stage instead of the earliest-pushed one. */
  console.error(tag + " " + act.noun + " FAILED — " + census + " [verdict from the " + decidedBy + " stage(s)" +
                (vehicle.length ? "; " + vehicle.length + " vehicle stage(s) decided nothing" : "") + "]");
  console.error(tag + "   " + says);
  console.error(tag + "   " + stops);
  /* THE HOST IS IN THE DECIDING LINE FOR THE SAME REASON IT IS IN THE ROW: this is the sentence that gets
     quoted at another agent, and a verdict that does not say which host produced it is a verdict whose
     denomination the reader has to go and look up. */
  console.error(tag + "   deciding stage: " + bad.label + " [" + bad.kind.tag + "] (" + bad.host.tag +
                ") — " + bad.verdict);
  console.error(tag + "   exiting " + bad.code + ", which is that stage's own code — every category above " +
                "keeps a non-zero exit and none of them is forgiven here.");
  process.exit(bad.code);
}
