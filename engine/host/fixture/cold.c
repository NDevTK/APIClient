#include "test_forced_rows.h"
#include "test_forced_host.h"
#include "solver/cold.h"
#include "solver/lineage.h"
#include "solver/engine.h"
#include "core/wasm/store.h"
#include "core/wasm/module_record.h"
#include "core/wasm/linear_memory.h"

/* Whether `v` owns a WebAssembly store, or a module record, for cold_park_born_count. */
static bool tf_wasm_store_is(JSValueConst v) { return wasm_store_of(v) != NULL; }
static bool tf_wasm_module_record_is(JSValueConst v) { return wasm_module_record_part(v, WASM_RECORD_BYTES) != NULL; }

/* The rows of the park and resume sessions. */
static void probes_park_resume(const char *js, Probe *tab, int *n) {
    /* THE PROBES, DECLARED ONCE. This was a 46-term conjunction and a separate printf listing 43 of them, which
       is two hand-maintained lists of the same thing — so a probe could be computed and joined to NEITHER, and
       one immediately was: `clone_body` asserted §6.4 clone() and the gate never read it, so the fixture
       reported PASS on a result nothing had checked. A row here is what makes a probe a probe: the gate walks
       it and the report walks it, and a probe that is not declared does not exist rather than silently passing.
       THE @S VERDICTS ARE ROWS TOO, for the same reason — they were a second conjunction with its own printf
       below this table. One table, one gate, one report, one selector.*/
    /* THE CROSS-SESSION ROUND TRIP'S OWN STATEMENTS, one per record kind at each end, because "it resumed" is
       the observation that cannot distinguish an exercised tier from an unexercised one. The park's four
       numbers and the resume's four are the SAME four, so a kind written at one end and not rebuilt at the
       other is visible as a pair rather than inferred from a total.
       A ROW THAT READS 0 IS THE FORCING FUNCTION, NOT A FLAKE. `park-deep` at 0 means the eviction landed
       before any flow had forked, so the residue is the `f-,<val>` a park before the first pick already writes
       and the segment rebuild did not run. `park-cand` at 0 means no @S candidate session was live when the
       park was taken, so no attacker text crossed and park_hex/park_unhex did not. Neither is a reason to
       soften the row — each names exactly which arm went unexercised, which is the whole reason the census is
       per kind, and fixture_want_park is where the moment is chosen. */
    int cold_park_wrote = g_sess == SESS_PARK && cold_park_records() > 0;
    int cold_park_deep  = g_sess == SESS_PARK && g_cp.segs > 0;
    int cold_park_cand  = g_sess == SESS_PARK && g_cp.cands > 0;
    /* The members this park wrote that a same-build resume still replays, each counted with its kinds of
       unwritten part (solver/cold.h's ColdParkCross): the debt the cross-session writers retire, stated. */
    ColdParkCross tf_cross;
    cold_park_cross(&tf_cross);
    int cold_park_cross_rp = g_sess == SESS_PARK && tf_cross.replays > 0 &&
                             tf_cross.unstarted + tf_cross.restorable + tf_cross.replays == g_cp.flows + g_cp.cands;
    /* The heap slots in the cross-session form: written at the park (some member's head) and, at the resume of
       the same build, every such record read against the fresh seal and written again byte for byte. */
    int cold_park_cross_slots = g_sess == SESS_PARK && g_cp.heads > 0;
    long tf_cross_read = g_cr.born + g_cr.heapsegs + g_cr.heads + g_cr.pin_segs + g_cr.pin_blobs + g_cr.registers;
    int cold_resumed_cross_slots = g_sess == SESS_RESUME_SAME && g_cr.same_build && g_cr.heads > 0 &&
                                   g_cr.cross_identical == tf_cross_read &&
                                   g_cr.cross_differs == 0 && g_cr.cross_refused == 0;
    /* The path constraint in the cross-session form, at both ends in the same way: members' blobs written at the
       park, and at the resume of the same build every 'q' and 'n' record rebuilt and written again byte for byte. */
    int cold_park_cross_pins = g_sess == SESS_PARK && g_cp.pinblobs > 0;
    int cold_park_cross_reg = g_sess == SESS_PARK && g_cp.registers > 0;
    /* A component record whose layout states a cross-session form (solver/cow.h's CowRecordCross) was handed to
       the park's heap records: the WebAssembly memory's size and chunks, which this document's module writes. */
    int cold_park_cross_hostrec = g_sess == SESS_PARK && cow_host_rec_crossed() > 0;
    /* A Set/Map record entry of this document's shared Map, which each arm mutates, was handed to the park's heap
       records (cow_map_cross_each). Whether a record holding one is written is the other gaps' question. */
    int cold_park_cross_map = g_sess == SESS_PARK && cow_map_crossed(0) > 0;
    /* A component record whose layout names its pointer fields was handed to the park's heap records: this
       document's WindowProxy, which each arm renames. */
    int cold_park_cross_named = g_sess == SESS_PARK && cow_host_rec_named_crossed() > 0;
    /* This document's WebAssembly memory (`wmem`), born after the seal, was written by content in a born record,
       by its class's record layout; and its store (`wst`) was too, with the store's instance and the module
       record the instance borrows its parts from. */
    int cold_park_cross_memory = g_sess == SESS_PARK && cold_park_born_count(wasm_memory_is) > 0;
    int cold_park_cross_store = g_sess == SESS_PARK && cold_park_born_count(tf_wasm_store_is) > 0 &&
                                cold_park_born_count(tf_wasm_module_record_is) > 0;
    /* A member every part of which is written in the cross-session form, which a same-build resume could restore
       without replay. */
    int cold_park_cross_restorable = g_sess == SESS_PARK && tf_cross.restorable > 0;
    /* …and each 'h' and 'p' record's delta rebuilt from what its read built (cow.h's cow_seg_cross_read), walked
       again as the park walked it, handing the same values. */
    int cold_resumed_cross_deltas = g_sess == SESS_RESUME_SAME && g_cr.same_build && g_cr.deltas_identical > 0 &&
                                    g_cr.deltas_differs == 0;
    int cold_resumed_cross_pins = g_sess == SESS_RESUME_SAME && g_cr.same_build && g_cr.pin_blobs > 0 &&
                                  g_cr.cross_identical == tf_cross_read &&
                                  g_cr.cross_differs == 0 && g_cr.cross_refused == 0;
    int cold_resumed_cross_reg = g_sess == SESS_RESUME_SAME && g_cr.same_build && g_cr.registers > 0 &&
                                 g_cr.cross_identical == tf_cross_read &&
                                 g_cr.cross_differs == 0 && g_cr.cross_refused == 0 &&
                                 g_cr.standings_same == g_cr.registers;
    /* The programs whose bodies the cross-session records name, written at the park. Their read by locator is
       flow_graph_cross_body_selftest's, in every session: this fixture writes no record holding a body yet, since
       each such record has another gap. */
    int cold_park_scripts = g_sess == SESS_PARK && g_cp.scripts > 0;
    /* AND BENEATH ALL THREE OF THEM, THE PARK'S REACHABILITY LADDER — because every row above is an OUTCOME
       row and `park-wrote=0` is ONE column over a CONJUNCTION. solver/cold.h has already counted what that
       column folds: FOUR conjuncts, hence fifteen non-satisfying states, every one of them reported as the
       same 0. They do not take the same work — a conjunct that NEVER ROSE wants its producer built, and
       conjuncts that each rose and never COINCIDED want a different moment — so they may not share a number.
       THE DISCRIMINATOR ALREADY EXISTED AND THIS TABLE COULD NOT SEE IT, which is the whole of what this
       closes. cold_preview_census is raised INSIDE cold_park_preview, BEFORE any host's conjunction runs, and
       it is published on the RESULT document's `_cold` line — a DIFFERENT document from this one, which this
       stage's verdict never reads. So a build can FAIL on `park-wrote=0` while the three rows that attribute
       that 0 are printed by the same process, a few hundred bytes away, and joined to nothing: the
       write-with-no-reader half of the defaulted-field defect, with the reader one document over.
       IT DERIVES FROM THAT ACCESSOR AND RESTATES NOTHING. Every row here is read off ColdPreviewCensus, so a
       conjunct added to the moment grows a counter there and this ladder goes stale LOUDLY; a second walk of
       the frontier written here would be the second copy an auditor may not keep.
       THE THREE OUTER RUNGS ARE A CHAIN AND THE CHAIN IS ASSERTED BELOW RATHER THAN DESCRIBED. `park-asked`
       is the REACHABILITY clause — did any host consult this tier at all — and a 0 there makes every park row
       beside it UNATTRIBUTABLE rather than false. `park-residue` says some consultation stood at a residue
       the park would have WRITTEN, as against found EMPTY or REFUSED; that is the TIER'S own verdict on the
       ask and restates no host's moment. `park-moment` says this host's conjunction held at one of them.
       Each implies the one below it, and `park-wrote` implies all three, so the LOWEST 0 localises.
       AND THE THREE CONJUNCT ROWS BETWEEN THEM ARE SIBLINGS AND NOT RUNGS, said plainly because reading them
       as a ladder is exactly the error a ladder's discipline exists to prevent. They are the three facts the
       moment is a conjunction OF: each may rise without the others, none implies another, and `park-moment`
       is 1 only when all three stood at ONE ask. A row that does not imply its neighbour is a finding, so
       these are not dressed as one. */
    ColdPreviewCensus pvc;
    int cold_park_asked, cold_park_residue, cold_park_moment;
    int cold_park_mom_deep, cold_park_mom_orphan, cold_park_mom_commit, cold_park_mom_restorable;
    const char *park_asked_why =
        "no host consulted the cold tier in this session — `previewAsks` is 0. That counter is raised inside "
        "cold_park_preview BEFORE any host's conjunction runs, so this is the positive statement that the "
        "seam was never reached, and every park row printed beside it is UNATTRIBUTABLE rather than false. "
        "Read engine_set_park_hook's call site and run_scheduler's loop; nothing in cold_park is implicated.";
    const char *park_residue_why =
        "the tier was consulted and NO consultation stood at a residue it would have WRITTEN — every ask took "
        "its EMPTY or its REFUSING arm, which are the two `previewAsks` arms `previewAsksWritable` is not "
        "(cold.c asserts the three partition it). That is a statement about this DOCUMENT and about "
        "cold_park_flow's refusal, never about a moment: a park taken at any of those asks would have written "
        "no bytes at all, or aborted at the member holding a task a replay will not re-cause.";
    const char *park_mom_deep_why =
        "no consultation stood at a CANDIDATE SESSION ON A FROZEN DECISION SEGMENT (`previewAsksWithDeepCands` "
        "is 0) — the one member whose record carries attacker text AND names a segment ordinal, which is what "
        "makes one residue cross park_hex and the 's' ordinals at once. `previewAsksWithCands` and "
        "`previewAsksWithDeep` on the same line say whether either half ever stood alone, and this row is "
        "bounded by both of them rather than by their conjunction.";
    const char *park_mom_orphan_why =
        "no consultation stood at a DRIVEN ORPHAN (`previewAsksWithOrphans` is 0), so no ask would have "
        "written an 'o' record and the next session would inherit this document's explored paths and none of "
        "its uncalled code. A drive is seeded when a flow has run out of everything else, so a 0 here is a "
        "moment standing AHEAD of the drives rather than a document that has none.";
    const char *park_mom_commit_why =
        "no consultation stood at a member HOLDING a commitment (`previewAsksWithCommits` is 0), so no ask "
        "would have written an 'r' record. READ IT WITH THE TWO ROWS solver/cold.h NAMES FOR IT AND NEVER "
        "ALONE: `previewCommitRowsWritten` and `previewAsksAfterCommit` on the same `_cold` line separate its "
        "THREE states, and they take three different actions. No ledger row at all is a document in which no "
        "timeline ever received from a peer, and the work is the ROUTING (fixture_route_peer_post). Rows "
        "written with `previewAsksAfterCommit` 0 is a producer that ran entirely AFTER the last consultation, "
        "and the work is the MOMENT (fixture_cold_moment) — the tier is consulted BETWEEN slices, so a "
        "document whose receivers are born, commit and depart inside ONE of them reads here exactly like a "
        "document where nothing ever received. Asks taken after a row was written with this still 0 is the "
        "only one of the three that is a defect in the engine: a commitment left the frontier, which no walk "
        "of the registry can otherwise see.";
    const char *park_mom_restorable_why =
        "no restorable count stood above 0 (`asks_with_restorable` of cold_park_restorable's asks is 0): every "
        "member a park at those consultations would write has a part with no cross-session writer, so session "
        "TWO restores none. A count of 0 asks is a moment whose other conjuncts never held together.";
    const char *park_moment_why =
        "this host's conjunction never held at any consultation, so engine_request_park was never called, no "
        "park was taken, and every OUTCOME row beside this one is 0 about that rather than about the tier. "
        "The three conjunct rows printed with it say which of the facts it is a conjunction of never rose; a "
        "run in which all three read 1 and this reads 0 is three facts that never COINCIDED, and the fix for "
        "that is the moment and never the park.";
    /* READ AND NOT ASKED, exactly as the latch beside it is: this call is a copy of a static plus one
       monotonicity check, and cold_park_preview — the thing that would move these counters — is not on it. */
    cold_preview_census(&pvc);
    cold_park_asked      = g_sess == SESS_PARK && pvc.asks > 0;
    cold_park_residue    = g_sess == SESS_PARK && pvc.asks_writable > 0;
    cold_park_mom_deep   = g_sess == SESS_PARK && pvc.asks_with_deepcands > 0;
    cold_park_mom_orphan = g_sess == SESS_PARK && pvc.asks_with_orphans > 0;
    cold_park_mom_commit = g_sess == SESS_PARK && pvc.asks_with_commits > 0;
    cold_park_mom_restorable = g_sess == SESS_PARK && pvc.asks_with_restorable > 0;
    cold_park_moment     = g_sess == SESS_PARK && fixture_cold_moment_met();
    /* THE CHAIN, ASSERTED AND NOT DESCRIBED — which is what makes "the lowest 0 localises" a contract rather
       than a reading convention, and it is the one claim neither file can make alone: cold.h holds the census
       and says outright that it never has to know what any host asked for, and this host holds the latch. */
    DCHECKF(!cold_park_moment ||
            (pvc.asks_with_deepcands > 0 && pvc.asks_with_orphans > 0 &&
             pvc.asks_with_commits > 0 && pvc.asks_with_restorable > 0 && pvc.asks_writable > 0),
            "this host latched its park moment and the tier's own ask census did not record the conjuncts it "
            "latched on: deepcands at %ld ask(s), orphans at %ld, commits at %ld, restorable at %ld, writable %ld "
            "of %ld ask(s). "
            "The latch is set from ONE cold_park_preview call and the cold_park_restorable call after it, which "
            "raise every one of those counters before returning, so they cannot disagree unless a conjunct was "
            "read from somewhere other than the tier — which makes this row a statement about a frontier the "
            "census never saw",
            pvc.asks_with_deepcands, pvc.asks_with_orphans, pvc.asks_with_commits,
            pvc.asks_with_restorable, pvc.asks_writable, pvc.asks);
    DCHECKF(!cold_park_wrote || cold_park_moment,
            "this session wrote %ld park record(s) and its own moment never latched. engine_request_park has "
            "exactly one caller reachable from this program — run_scheduler's park hook, which is "
            "fixture_want_park — so a residue written without the latch is a second door into cold_park, and "
            "the ladder printed above it stops being able to say why a park did or did not happen",
            cold_park_records());
    int cold_resumed_any   = tf_resuming() && (g_cr.flows + g_cr.cands) > 0;
    int cold_resumed_segs  = tf_resuming() && g_cr.segs > 0;
    int cold_resumed_cand  = tf_resuming() && g_cr.cands > 0;
    /* The same binary over the same document seals the same baseline, so session TWO reads its residue's build
       as its own: the precondition of a restore without replay (solver/cold.h's ColdResumed build rows). */
    int cold_resumed_same  = g_sess == SESS_RESUME_SAME && g_cr.same_build == 1;
    /* The same-build decision rests on the host's records: the residue resumed as the same build under its own
       writer record, is refused under a record naming another binary while it claims this one, and replays when
       it and the record both name another binary. */
    /* A resume reading its residue as another binary's restores nothing: every record the same build reads
       against its seal is skipped, and every member replays its recipe. */
    int cold_resumed_other = g_sess == SESS_RESUME_OTHER && g_cr.binary_differs == 1 && tf_cross_read > 0 &&
                             g_cr.cross_skipped == tf_cross_read && g_cr.scripts_skipped == g_cr.scripts &&
                             g_cr.replies_skipped == g_cr.replies && g_cr.rows_skipped > 0 &&
                             g_cr.restores_owed == 0 && g_cr.restored == 0;
    int cold_resumed_writer = g_sess == SESS_RESUME_SAME && g_cr_writer_own.same_build == 1 &&
                              g_cr_writer_forged.writer_disagrees == 1 && g_cr_writer_forged.same_build == 0 &&
                              g_cr_writer_forged.binary_differs == 0 && g_cr_writer_other.binary_differs == 1 &&
                              g_cr_writer_other.writer_disagrees == 0;
    /* AND THE 'w' ARM AT BOTH ENDS, WHICH THE PASS SENTENCE HAS BEEN CLAIMING WITHOUT A ROW BEHIND IT. That
       sentence says the residue is "every record kind this document can produce", and solver/cold.h declares
       'w' A KIND for a reason it states outright — "there are as many as this instance answered peers, and zero
       is a real and different answer" — so the claim was true of four kinds and asserted of five. The columns
       for it were ADDED to @COLDPARK/@COLDRESUME with the note that a kind written and never reported is a kind
       "whose absence and whose zero read alike", and then nothing read them: `g_cp.worlds` and `g_cr.worlds`
       were printed and joined to no row, which is the write-with-no-reader half of the same defect the probe
       table exists to close. TWO ROWS AND NOT ONE, because the ends fail differently and independently: a park
       that carried no peer segment is a fixture that never materialized one, and a resume that re-materialized
       none out of a residue that carried one is cold_resume's 'w' arm — and those were the same absent number
       until these columns existed. */
    int cold_park_world    = g_sess == SESS_PARK && g_cp.worlds > 0;
    int cold_resumed_world = tf_resuming() && g_cr.worlds > 0;
    /* AND THE 'r' ARM AT BOTH ENDS — the LAST kind of this grammar that had a counter at each end and no
       producer anywhere, which is a different absence from the one the 'w' rows closed and reads identically.
       A commitment is a fact about a RECEIVER (solver/flow.h), and the only host that had ever taken a park
       stood in for a SENDER — so both halves were written, both were counted, and the pair `commits 0→0` was
       a residue of nothing rather than a tier that works. What produces one is a peer's posted message routed
       in (fixture_route_peer_post) and a timeline of this document taking it; what makes the park MEET one is
       that the moment now asks the residue rather than the clock.
       TWO ROWS AND NOT ONE, for the reason the 'w' pair gives: the ends fail differently and independently. A
       park carrying no commitment is a fixture whose peer never posted or whose frontier never received; a
       resume that rebuilt none out of a residue that carried one is cold_resume's 'r' arm, and those were the
       same absent number until these rows existed.
       AND THERE IS NO 'm' PAIR BESIDE THEM, WHICH IS NOW A STATEMENT ABOUT WHAT A ROW CAN ASSERT AND NOT
       ABOUT WHAT THE TIER CAN DO. The 'm' ROUND TRIP IS WHOLE — solver/cold.c rebuilds one through the entry
       that registers its arrival, so the moment no longer excludes it and the residue carries whatever the
       frontier had not yet received. What it may not do is ASSERT one: whether any member still holds an
       undelivered record at the instant the park is taken is a property of the SCHEDULE, so a row demanding
       `delivers > 0` would be a green that depends on the interleaving, which §Testing names as the shape a
       loaded machine falsifies. The `delivers p→r` pair the round-trip report prints says what crossed
       without claiming a number this fixture can guarantee. */
    int cold_park_commit    = g_sess == SESS_PARK && g_cp.commits > 0;
    int cold_resumed_commit = tf_resuming() && g_cr.commits > 0;
    /* AND THE ARM THAT CARRIES CODE THE PAGE NEVER RAN. `park-orphan` says the residue names a FUNCTION and not
       only paths; `resumed-orphan` says the rebuild turned that name back into a drive waiting for its body;
       `resumed-orphan-met` says a take in this session actually handed one over, which is the only one of the
       three that can distinguish a locator that works from a locator that merely round-trips as text.
       AND THE FOURTH IS THE ONE THAT CANNOT BE PASSED BY A LOCATOR THAT NAMES THE WRONG THING: no waiting drive
       FINISHED without a body. The document's uncalled function forks arms, so several flows carry ONE locator
       and every one of them has to be handed the body — a route that satisfied the first and left the rest
       would pass `resumed-orphan-met` and fail only here. It is the engine's own count, asked of it rather than
       parsed back out of a log line. */
    long orphan_met = 0, orphan_unmet = 0;
    int cold_park_orphan, cold_res_orphan, cold_res_orphan_met, cold_res_orphan_all;
    engine_orphan_claims(&orphan_met, &orphan_unmet);
    cold_park_orphan    = g_sess == SESS_PARK && g_cp.orphans > 0;
    cold_res_orphan     = tf_resuming() && g_cr.orphans > 0;
    cold_res_orphan_met = tf_resuming() && orphan_met > 0;
    /* AND IT IS CONJOINED WITH THE REBUILD THAT MAKES IT A STATEMENT, because `orphan_unmet == 0` ALONE is
       VACUOUSLY TRUE in exactly the session where every row beside it reads 0. The proof needs no run and is
       already asserted one file over: solver/result.c's `resumed.orphans > 0 || (claims_met == 0 &&
       claims_unmet == 0)` says a rebuild that carried no locator cannot have lost a claim — so a resume
       handed NO residue read 1 here while `resumed`, `resumed-orphan` and `resumed-orphan-met` all read 0,
       and that 1 read as a pass in the one state where it was a statement about nothing.
       IT IS THE MIRROR OF THE ROWS AROUND IT AND SO THE ONE THIS TABLE COULD NOT SEE. A row whose sides
       cannot disagree while its own precondition is shut is not a weak assertion, it is a NON-assertion
       wearing a row's clothes, and it is invisible precisely because it is GREEN — every mechanism here for
       a 0 read past it.
       THE CONJUNCT MAKES IT SAY WHAT THE PARAGRAPH ABOVE SAYS IT SAYS — drives came back AND not one of them
       finished without a body — and makes it GATEABLE on the row that says drives came back, so its 0 is
       published as entailed rather than counted as a second finding. It changes no verdict: the state it
       turns from 1 to 0 is one in which `resumed-orphan` is already 0 and the run already fails there. */
    cold_res_orphan_all = tf_resuming() && g_cr.orphans > 0 && orphan_unmet == 0;
    /* And every resumed drive built its call at the slot its record took the seed at, never ahead of the replay:
       a call built before the slots in front of the seed leaves the path there, and every record sharing the
       prefix up to it then resumes as one timeline, whose arms the park writes as twin records. */
    long resumes_built = 0, resumes_off = 0;
    engine_orphan_resumes(&resumes_built, &resumes_off);
    int cold_res_orphan_at = tf_resuming() && resumes_built > 0 && resumes_off == 0;
    /* The path counters at both ends: every rebuilt member is handed its parked counters. A replaying member's
       agreement with them is counted (standMet, standLeft) and asserted only of a restored member (flow.c's
       flow_resume_meet), and every member whose gap set is empty is restored. Each flow's record scalars travel beside its counters
       and are read back identical, and so are its decision state, assumptions, program rows, paid parses,
       sources and the reply records its register names where it holds any. */
    long stand_armed = 0, stand_met = 0, stand_left = 0;
    int cold_park_counters, cold_res_stand;
    flow_resume_stand(&stand_armed, &stand_met, &stand_left);
    cold_park_counters = g_sess == SESS_PARK && g_cp.counters > 0 && g_cp.scalars == g_cp.counters;
    cold_res_stand     = tf_resuming() && g_cr.counters > 0 && stand_armed == g_cr.counters &&
                         g_cr.scalars_identical == g_cr.counters && g_cr.assumed_differ == 0 &&
                         g_cr.program_rows > 0 && g_cr.rows_differ == 0 && g_cr.cuts_differ == 0 &&
                         g_cr.sources_differ == 0 && g_cr.gapsets == g_cr.counters && g_cr.gapsets_differ == 0 &&
                         g_cr.decisions > 0 && g_cr.decisions_differ == 0 && g_cr.paid > 0 && g_cr.paid_differ == 0 &&
                         g_cr.replies > 0 && g_cr.replies_differ == 0 && g_cr.restored == g_cr.restores_owed;
    /* A restore is the parked member: each restored member's lineage parks in its session exactly what the same
       member's lineage parks in the run that never parked (--cold-whole), and some lineage parks a request, so the
       two sets are not both empty. The whole run's own rows say it reached the moment and that its lineages
       parked anything after it. */
    long whole_emitting = 0, moment_emitting = 0;
    const char *whole_why = NULL;
    int cold_res_whole = g_sess == SESS_RESUME_SAME && fixture_whole_same(&whole_emitting, &whole_why);
    /* A restored member's request the zone took before the park is awaited from that send, never asked again. */
    int cold_res_late = g_sess == SESS_RESUME_SAME && g_cr.restored_awaited > 0 && g_cr.restored_tracked == 0 &&
                        g_tf_late.kept_served > 0;
    int cold_whole_tagged = g_sess == SESS_WHOLE && g_moment_tagged > 0, cold_whole_emits;
    /* A re-park is taken over a frontier of stubs no pick reached, restoring and unwritten both, and it writes
       every member the session resumed. */
    int cold_repark_stubs = g_sess == SESS_REPARK && g_repark_restoring > 0 && g_repark_unwritten > 0;
    int cold_repark_wrote = g_sess == SESS_REPARK && cold_park_records() > 0 &&
                            g_cp.flows + g_cp.cands == g_cr.flows + g_cr.cands;

    for (int i = 0; g_sess == SESS_WHOLE && i < lineage_count(); i++) {
        const char *const *reqs;

        if (lineage_requests(i, &reqs) > 0) moment_emitting++;
    }
    cold_whole_emits = g_sess == SESS_WHOLE && moment_emitting > 0;
    /* AND THE QUESTION A PEER ASKED, HANDED BACK RATHER THAN CARRIED. `park-remoteop` is the row about the
       refusal that used to abort here: a park that MET a STARTED cross-agent operation — a program mid-run with
       the zone's rendezvous token on its row — and returned it. A 0 is not a flake and not a reason to soften
       the row, AND IT IS NOT A MOMENT THAT WAS CHOSEN BADLY EITHER, which is what this comment used to say and
       what sent a reader to fixture_cold_moment to fix something that is not there. NO MOMENT THIS HOST CAN
       NAME CONTAINS ONE: the hook is asked between two slices, flow_perform appends the operation's program to
       a RUNNABLE row, and a runnable member is in neither the stall nor the exhausted exit — so the started
       state is strictly intra-slice and the only exit that could end a slice over one is the work quantum. The
       moment's own paragraph carries the argument in full.
       SO THIS ROW IS NARROWER THAN engine_retract_span, BY EXACTLY ONE LOOP, and that is what a 0 here says.
       WHAT IS NOT COVERED: the `dyn_token` strip — the `g_retract_started++` loop — which no park this fixture
       takes has ever reached.
       WHAT THE NEXT DIFF BUILDS IS TWO INDEPENDENT THINGS, AND THE CLAUSE THAT STOOD HERE NAMED ONE. It is
       recorded rather than deleted because the half it named is CORRECT about this engine, so a reader who
       re-derives it will re-derive that half and stop exactly where its author stopped. It read: a provider
       payment that asks the operation and does NOT answer the replies its members are parked on, so each
       member converts the arrival to a row and then re-blocks at the cursor it was already owed a reply at,
       leaving the token on an un-run appended row while every member is host-owed. That is the condition
       under which a token SURVIVES a slice, and it says nothing about the condition under which one comes to
       EXIST — which is the half this host fails, and the half no provider schedule can reach.
       THE TWO ARE LABELLED BY WHEN THEY LAND AND NOT BY THE ORDER THEY WERE DERIVED IN, which is a repair
       to this paragraph rather than to the argument under it. They were numbered (1) and (2) in the order
       above, with the LANDING order stated in the sentence beneath them — and a numbered list is read as
       an instruction while a sentence under one is read as commentary, so the labels said to build the
       window first and the sentence said not to. The cost of taking the labels is named below and is not
       hypothetical: three rungs that pass today go to 0.
       (SECOND TO LAND) A PICK MUST HAPPEN BETWEEN THE ASK AND THE PARK, AND ON THIS HOST NONE DOES. run_scheduler's loop
       is hook, engine_sched_step, payment; `fixture_ask_remote_op` is called from the PAYMENT; and
       engine_sched_slice honours engine_request_park BEFORE its pick loop. The moment is LATCHED, so the
       consultation after the one that asked returns 1 and the park is taken with the frontier untouched —
       ZERO picks, so flow_perform cannot run whatever the provider does about replies. fixture_cold_moment's
       own paragraph states that seam correctly ("there is no gap for the scheduler to work in"), and the
       clause above was written as though the gap an ASK needs were the gap that paragraph denies. They are
       two different gaps: that paragraph is about a STARTED operation surviving a slice, this is about one
       ever starting, and the second is upstream of everything the clause described.
       (FIRST TO LAND) AND THE CURSOR MUST STAND AT A ROW THE MEMBER CANNOT PASS, WHICH IS ONE KIND AND THIS DOCUMENT HAS
       NONE OF IT. flow_step's sequence arm stands ABOVE every resting arm, so a member whose sequence was
       EXHAUSTED and which gains one appended row has `script_i < dyn_n` at a compilable row, sets
       `seq_compiles` and RUNS the operation on its very next step — after which flow_answer_perform has
       cleared the token and the strip finds nothing. The only cursor this engine cannot pass is a
       DYN_SCRIPT_SRC row whose bytes have not come back: that arm sets `seq_awaits`, compiles nothing and
       rests. HTML_COLD's fetches are UNAWAITED, so its members rest on `pending_outstanding` with the
       sequence exhausted, which is precisely the shape that runs the appended row. "The replies its members
       are parked on" is true of this document and is the wrong KIND of reply.
       SO THE ORDERED SUBPROBLEMS ARE, AND THE ORDER IS A LANDING ORDER: first a row in this document whose
       reply the provider withholds across the park, so a member rests at a cursor the append lands BEHIND;
       then the ask moved one consultation ahead of the park request, so a slice runs between them. NEITHER
       IS LANDABLE ALONE and the second is the dangerous one — the window without the blocked cursor lets the
       operation COMPLETE in that slice, which takes `park-remoteop-asked`, `-many` and `-once` from 1 to 0,
       so a diff that builds the window first regresses the three rungs that currently pass.
       BOTH ARE BUILT AND THEY LANDED AS ONE DIFF, for exactly the reason the sentence above gives: neither
       moves this row alone and the second REGRESSES three rungs alone, so there was no coherent smaller
       landing to make. The first is an external script at the end of HTML_COLD that fixture_provide
       DECLINES; the second is one declined consultation at the tail of fixture_want_park. The token claim
       is asserted beside the census below, after the park, so it holds whichever exit took the park.
       WHAT IS STILL A RESIDUAL AFTER THEM, because building a precondition is not the same as discharging
       the question: this row reads the STRIP, and the two halves only make the strip REACHABLE. A 0 here
       means engine_retract_span walked a frontier that held a token and stripped nothing, which is a
       DEFECT and no longer a named residual, and the census assert aborts on it in a dev build.
       The `unaskable` declaration below is left exactly as it is: it retires itself the moment the
       cross-agent-operation arm of `stepUnitRuns` leaves 0, with no edit at that line.
       AND THE INDEPENDENT WITNESS FOR THE FIRST HALF ALONE IS `fork-over-a-declined-request`, which stands
       in this host's NEVER-run list beside `cross-agent-operation` and `await-a-refused-request`. A build
       that moves one and not the other is diagnosable: the decline arm running with this row still 0 says
       the window did not open, and this row moving with that arm silent is not a reading this diff can
       produce at all.
       AND THE `SCOPE OF THE FIRST IS SHORT BY ONE FILE` CLAUSE IS REFUTED AT THE ONE FILE IT NAMES. It is
       REWRITTEN RATHER THAN DELETED because every step of its reasoning is sound and a reader who re-derives
       it reaches the same conclusion: it read that
       `the provider withholds` names a thing fixture_provide MAY NOT DO, that the first park to try it would
       abort in dev at run_scheduler's `engine_pending_fetches() == ` empty DCHECK, and that what the first
       subproblem needs is a DELIBERATE decline the provider STATES — "That is a change in solver/engine.c".
       THE DECLINE IS ALREADY BUILT AND NOTHING IN solver/engine.c HAS TO MOVE.
       `engine_decline(ctx, method, url, reason)` answers the SAME (method, url) pair `engine_provide` answers
       and is declared beside it; `engine_pending_fetches` SKIPS a refused entry, reading
       `pending_entry_declined` in the same expression that skips an ANSWERED one, so the assert the clause
       names cannot fire on one; a refusal leaves `haveValue` CLEAR, so the flow stays PARKED rather than
       being handed a network error it never observed; and `flow_decline_fork` already names THIS document's
       shape in its own words — "a document's own external script parks at its sequence row with no frame at
       all". That waiting arm is FRAMELESS, which is what carries it past the `if (!flow_frame(f))` block head and
       in front of flow_perform_pending, and its cursor stands at the DYN_SCRIPT_SRC row that sets
       `seq_awaits` — the one cursor this engine cannot pass, which is exactly what the first subproblem asked
       for and reported as absent.
       SO THE SCOPE OF THE FIRST IS ONE FILE AND IT IS THIS ONE: fixture_provide DECLINES one address this
       document names instead of providing it. A diff that obeyed the retired clause would have built a SECOND
       spelling of a decline beside engine_decline, which is the dual-system rot a superseded system may not
       be kept as, reached by a reader who had no reason to grep for a mechanism the clause told them was
       absent.
       WHETHER IT WAS STALE OR FALSE AT BIRTH IS NOT ESTABLISHABLE FROM THIS CHECKOUT, which is a result and
       not a failure to look: `git rev-parse --is-shallow-repository` answers true here, so a pickaxe reports
       the graft commit for every pre-existing line and cannot tell the two apart. What is recorded instead is
       the METHOD, because that is the half which predicts the next one: the clause reasoned from ONE register
       and ONE assert and never asked what ELSE a record may carry, so it enumerated TWO states of a field
       that has THREE — answered, outstanding, and REFUSED.
       THE DERIVATION RATHER THAN THE COORDINATE, because the lines move:
       `git grep -n 'int engine_decline' engine/host/solver/engine.c` names the entry,
       `git grep -n pending_entry_declined engine/host/solver/engine.c` names the skip that keeps a refused
       entry out of the join that assert reads, and
       `git grep -n 'external script parks at its sequence row' engine/host/solver/engine.c` names the fork
       arm that already takes this document's own external script as one of its two shapes.
       RETIREMENT: this record goes when fixture_provide declines an address of this document, because the
       clause is then built rather than described.
       AND THE OTHER HALF IS STRONGER THAN IT WAS STATED, WHICH IS WORTH THE SAME AS THE CORRECTION: the
       zero-pick window is not a property of this host's schedule that a cleverer moment could dodge, it is
       FORCED. The conjunction fixture_cold_moment latches reads state that only a STEP changes; the loop is
       hook, step, payment, so the payment is the FIRST consultation after any step and the hook is the
       SECOND — the latch can only ever be taken at a payment, and fixture_provide asks the operation on the
       very line that takes it. `on this host none does` is therefore `none can, while the moment is a
       function of post-step state`, and fixture_want_park now asserts the consequence at the seam rather than
       leaving it to be re-derived from three rows reading 0.
       (The seam the surviving half rests on is flow_step's own order, and it is RE-DERIVED here rather than
       inherited: the `flow_perform_pending` branch sits under `if (!flow_frame(f))` and ABOVE both the networking
       delivery and the sequence arm, so a member with no live frame that is owed a reply converts an arrival
       to a row on one step and reports OWED on a later one. A member parked MID-FRAME never reaches that
       branch at all — JS_ResumeParkedFlow answers first — which is why the clause says "at the cursor it was
       already owed a reply at" and not "mid-expression".)
       RETIREMENT: this record goes when a park this fixture takes raises `g_retract_started`, because what
       is described above is then held by the assert at fixture_want_park rather than by this paragraph.
       HOW ITS ABSENCE SHOWS: this row reads 0 while all three rungs below it read 1 — the arrival-slot half of
       the same call having run over many timelines, handed back once, without the row half ever existing.
       AND THE THREE RUNGS BELOW IT ARE A LADDER FOR THE ACCESSOR'S REASON, WHICH IS THE CORRECTION THIS
       PARAGRAPH NEEDED MOST. The clause above says a 0 here shows "while `park-remoteop-once` reads 1" — and
       that clause was resting on a row which, at 0, could not have told the reader which of THREE things had
       happened. `flows > 1 && back == 1` folded the last-holder rule together with the precondition that makes
       it say anything, so a 0 was "the question was never asked" (nothing called engine_perform, or it attached
       to nothing), "it was asked and this document held it on ONE timeline" (a fixture problem — the row below
       asserts nothing over a single holder), and "it was asked, many timelines held it, and MORE THAN ONE
       notice left" (the per-flow hand-back, an engine defect). Those take three different fixes and had one
       column. Each rung has a strictly earlier observation site than the one above it, so the LOWEST 0 is the
       localisation, and every one of them is read off the same census — no rung is a new fact, which is what
       makes this a split rather than an addition.
       `park-remoteop-once` is the LAST-HOLDER rule and is the only rung a per-flow hand-back would fail.
       engine_perform attaches one question to EVERY live timeline, so a notice per holder would be one
       hand-back repeated once per member — and worse than noisy: the zone would be told to forget a token a
       surviving timeline is about to answer under, which its own assert catches one seam away from the engine
       that caused it. One question asked, many holders, exactly one notice.
       AND THE RUNGS ARE NOT ENTAILED, WHICH WAS CONSIDERED AND DECLINED RATHER THAN MISSED — recorded so
       the next reader does not "fix" it. A ladder is supposed to be a chain of implications, each rung
       implying the one below, and `-many` implies `-asked` while `-once` does NOT imply `-many` (one
       holder handing back once satisfies `back == 1` with `flows == 1`) and `park-remoteop` does not imply
       `-once` (two tokens last-held give `back == 2`; it holds today only because this fixture asks ONE
       operation, which is a property of the fixture and not of the ladder). So a 1 can stand above a 0.
       WHAT MAKES THAT SAFE IS THE SENTENCE ABOVE IT: each `why` states what ITS OWN rung observed and
       nothing about its neighbours, so the reader who takes the lowest 0 is correctly localised anyway —
       `-many`'s own text says in as many words that the rung above it decides a last-holder rule over a
       single holder and states NOTHING. All three available repairs are worse: folding `flows > 1 && back
       == 1` re-introduces the exact conflation this ladder was split apart to end, asserting the
       entailment aborts on a document that legitimately does not fork, and relaxing `== 1` destroys the
       last-holder rule the row exists for. A finding about a contract is a finding; it is not a licence to
       change the contract. */
    long retract_flows = 0, retract_started = 0, retract_back = 0;
    long perform_asks = 0, perform_attached = 0, perform_inherited = 0;
    int cold_park_remoteop, cold_park_remoteop_once, cold_park_remoteop_asked, cold_park_remoteop_many;
    int cold_park_remoteop_arrived, cold_park_remoteop_attached;
    engine_retract_census(&retract_flows, &retract_started, &retract_back);
    /* AND WHAT THE ASK SIDE DID, which is a different pair of events from what the RETRACTION found and was
       unpublished until there was a rung that needed it. Both are lifetime counts; see solver/engine.h. */
    engine_perform_census(&perform_asks, &perform_attached, &perform_inherited);
    /* THE CONTAINMENT, ASSERTED WHERE THE NUMBERS ARE IN ONE HAND rather than restated in either producer's
       header. A member holds a question only because engine_perform attached it there or because the member
       is a fork arm of a holder (engine_sibling_assemble copies both places a question lives), so the park's
       `flows` is bounded by `attached + inherited` — and that bound is the whole of why the ladder's lowest 0
       is a LOCALISATION rather than three readings of one number.
       IT IS ONE-SIDED ON PURPOSE. `attached <= perform_asks` is FALSE and asserting it would fire on the
       ordinary case: one arrival is attached to EVERY live timeline, so a forked document makes `attached`
       many times `asks` and no order between those two means anything at all. */
    DCHECK(retract_flows <= perform_attached + perform_inherited,
           "more members held a cross-agent question at this park than engine_perform ever ATTACHED plus the "
           "fork arms that inherited one — a question reached a flow's arrival slot or a program's row through "
           "neither the attach loop nor a fork, so a third path is writing the place the retraction walks");
    /* The token claim, made after the park rather than where this host requests it: solver/engine.c parks by
       two exits (the host's request, and a session closed over survivors resting on a refusal), both walk
       engine_retract_span, and only the first passes through fixture_want_park. `started` is the strip's own
       count, so it is the number of tokens on program rows at the instant the park walked. */
    DCHECK(g_sess != SESS_PARK || !fixture_op_asked() || retract_started > 0,
           "the peer's question was asked of this frontier and the park found no member holding its token on a "
           "program row — either no member was resting behind HTML_COLD's declined external script when the "
           "question arrived, or a member converted it and then completed it before the park. "
           "`fork-over-a-declined-request` in `stepUnitRuns` says whether the decline forked at all");
    /* THE LADDER'S SENTENCES — ONE PER RUNG, AND DELIBERATELY NOT COUNTED HERE, because a count beside the
       list it counts is the half nobody adds up and this one read FOUR for as long as the ladder had four.
       WRITTEN WHERE THE RUNGS ARE COMPUTED AND PRINTED WHERE A ROW IS 0. They
       stood here as comments, which is the one place a reader of a LOG never looks: probes_report narrates a
       0 row only when it carries a `why`, and this ladder carried none — so the lowest rung, whose 0 is a
       NAMED RESIDUAL and not a defect, printed a bare `park-remoteop=0` that a reader then has to localise
       out of a 28k-line file. MEASURED, and it cost a dispatched lane: that 0 was read as `the last zero`
       and briefed with three candidate mechanisms, every one of them about the park RESIDUE KINDS, when this
       row reads engine_retract_census and no park record at all. The printer's own comment already states
       the rule this follows — a 0 has two readings, answered-wrongly and never-reached, and per row the
       split is what a `why` and a ladder's lowest rung are for. The ladder was half of that pair.
       EACH SENTENCE STATES WHAT ITS OWN RUNG OBSERVED AND NOTHING ABOUT ITS NEIGHBOURS, because a rung
       cannot read them: probes_report prints the `why` of every 0 row, so a sentence asserting that another
       rung is 1 would be printed on the run where it is not.
       RETIREMENT: these go when a probe row's 0 cannot be printed without a diagnostic beside it. */
    /* Rung 0a: A PEER QUESTION REACHED THIS INSTANCE AT ALL. Its observation site is engine_perform's own
       first statement, which is strictly earlier than every rung above it and strictly earlier than the park,
       so a 0 here is a statement about the ASK PATH and can be about nothing else. It is also the rung that
       makes the three rungs above it statements rather than guesses: `retract_flows` is measured AT THE PARK
       and cannot distinguish a question that never came from one whose holders had gone.
       NO GATE: nothing below it implies it, so a gate would suppress it on the one run that most needs
       it. */
    const char *remoteop_arrived_why =
        "no cross-agent operation ever reached this instance — engine_perform was never called, so nothing was "
        "ever attached to any timeline and the park had nothing to walk. Read fixture_ask_remote_op and the "
        "moment that gates it, and the zone's routing; never engine_retract_span and never the attach loop, "
        "neither of which ran.";
    cold_park_remoteop_arrived = g_sess == SESS_PARK && perform_asks > 0;
    /* Rung 0b: AND IT WAS ATTACHED TO A TIMELINE. This is the one state neither of its neighbours can
       separate: engine_perform skips every live flow whose world CONTRADICTS the addressee the peer named, and
       its own `attached > 0` DCHECK is what fires in a dev build when that empties the loop — so a 0 here in
       RELEASE is that abort's silent form, and a 0 here in dev means the abort was bypassed and is itself the
       finding. Gated on the rung below, which it entails: nothing can be attached that never arrived. */
    const char *remoteop_attached_why =
        "a cross-agent operation ARRIVED and was attached to NO live timeline — every member's world "
        "CONTRADICTS the addressee the peer named. engine_perform's own `attached > 0` DCHECK carries what to "
        "build for it, which is that a document a peer still holds a reference into must keep the timelines it "
        "answered from alive. Nothing about the retraction walk is in question at this rung.";
    cold_park_remoteop_attached = g_sess == SESS_PARK && perform_attached > 0;
    /* Rung 1: the park MET a peer's question at all. */
    const char *remoteop_asked_why =
        "every member a question was attached to had LEFT THE FRONTIER before this park walked, so the walk "
        "found nobody holding one. This row is gated on `park-remoteop-attached`, so for it to be printed a "
        "question DID arrive and WAS attached — what its 0 says is that the timelines it was attached to are "
        "gone, which is the same capability engine_perform's `attached > 0` abort names from the other end. "
        "THIS SENTENCE USED TO READ `nothing was attached to any member at all — no peer question reached this "
        "frontier, so the walk's arrival-slot half never ran`, and it is kept because a reader who re-derives "
        "it from `retract_flows` will write it again: that is an assertion about the ASK SIDE, which this "
        "rung's predicate cannot make at all — `retract_flows` is measured AT THE PARK and reads 0 for three "
        "reasons that take opposite work. The two rungs below this one are what separate them. Read "
        "fixture_ask_remote_op only when `park-remoteop-arrived` is the lowest 0; never engine_retract_span.";
    cold_park_remoteop_asked = g_sess == SESS_PARK && retract_flows > 0;
    /* Rung 2: MANY timelines held the one question — the precondition that makes rung 3 a statement about a
       RULE rather than about a single free(). */
    const char *remoteop_many_why =
        "at most one member held a question, so the rung above decides a last-holder rule over a single "
        "holder and states nothing about a RULE. That is this DOCUMENT not forking, so the fix is in this "
        "fixture and not in the hand-back.";
    cold_park_remoteop_many = g_sess == SESS_PARK && retract_flows > 1;
    /* Rung 3: and exactly ONE notice left for it. */
    const char *remoteop_once_why =
        "the notice count is not 1. engine_perform attaches ONE question to EVERY live timeline, so above 1 "
        "is a per-flow hand-back — the zone told to forget a token a surviving timeline is about to answer "
        "under — and 0 is a question that left no notice at all.";
    cold_park_remoteop_once = g_sess == SESS_PARK && retract_back == 1;
    /* Rung 4: the named residual — a STARTED operation was met and its row stripped. */
    const char *remoteop_why =
        "no member carried a peer's rendezvous token on a PROGRAM ROW at this park. That is the `dyn_token` "
        "strip, and for a single-instance host it is a NAMED RESIDUAL rather than a defect — but the FIRST "
        "cause is not the one this string used to name, and is no longer the one that holds. BOTH HALVES THIS "
        "ROW WAITED FOR ARE BUILT: HTML_COLD ends in an external script fixture_provide DECLINES, so a member "
        "rests at the one cursor flow_step cannot pass and an appended row lands behind it; and this host now "
        "lets ONE slice of picks run between the ask and the park, so flow_perform can convert the question "
        "to a program row at all. The census asserts after the park, by either exit, that a token was on a "
        "row whenever the question was asked, so a 0 here beside `park-remoteop-arrived` at 1 is the STRIP. "
        "Read this row's banner, and never engine_retract_span. THIS ROW IS NOT ABOUT THE "
        "RESIDUE KINDS: it reads engine_retract_census, so what "
        "park.recipes carries, and whether a resume rebuilt it, says nothing about it in either direction. "
        "The rungs printed beside this one are where what the park DID exercise is stated. THIS ROW IS "
        "DECLARED UNASKABLE while the cross-agent-operation arm of `stepUnitRuns` stands at 0, so it is "
        "reported as a HOLE and never as a finding; the day a flow converts a queued operation to a program "
        "row it is a finding again, with no edit at that declaration.";
    cold_park_remoteop      = g_sess == SESS_PARK && retract_started > 0;
    /* AND WHETHER THIS RUN COULD PUT THE QUESTION AT ALL, READ OFF THE ENGINE RATHER THAN DECLARED BESIDE THE
       ROW. `g_retract_started` is raised in exactly ONE loop — engine_retract_span's `dyn_token` strip — and a
       row carries a token only through engine_queue_into, whose one call site passing a non-NULL token is
       flow_perform, which flow_step reaches through its STEP_UNIT_CROSS_AGENT_OP arm and nowhere else (a fork
       copies a token its parent already held, so it needs a parent that ran that arm). So
       `arms[STEP_UNIT_CROSS_AGENT_OP] == 0` is NECESSARY for this row's 0: no flow was ever stepped while
       holding a queued operation, so no row anywhere ever carried a token, so the strip had nothing to find.
       The row is then not a finding — it is a question this host could not put, which is what the banner above
       has said in prose since it was written and what nothing in the report could see.
       IT IS NOT SUFFICIENT AND MUST NOT BE, WHICH IS WHAT MAKES THIS A PRECONDITION AND NOT AN EXCUSE. Above
       0 the row is a STATEMENT again — a token reached a program row at some point, and whether one SURVIVED
       to the park is exactly what the row measures — so the day either of the banner's two ordered
       subproblems lands, this reads non-zero and a 0 here is a DEFECT once more with no diff at this line.
       That is the banner's own RETIREMENT condition, armed rather than described.
       IT IS THE ASK AND NOT THE OUTCOME, which is the distinction CLAUDE.md draws where an instrument sits
       over a gate that may legitimately decline: a gauge of tokens on rows reads the same fact the ROW
       reads (is a token on a row NOW) and would answer 0 for both meanings at once, while this counts the
       step that PRODUCES one. The banner one function down already rejects that spelling as a conjunct for
       the same reason — a sampled value that is never true latches nothing.
       A LIFETIME COUNTER, so "ever" is what it answers: solver/engine.h's EngineStepUnitRuns is a lifetime
       histogram and engine.c refuses to reset it at a session boundary, which is the one property that makes
       a reading taken at the park a statement about the whole run rather than about this instant. */
    EngineStepUnitRuns remoteop_steps;
    int cold_park_remoteop_unaskable;
    engine_step_unit_runs(&remoteop_steps);
    cold_park_remoteop_unaskable =
        g_sess == SESS_PARK && remoteop_steps.arms[STEP_UNIT_CROSS_AGENT_OP] == 0;
    /* The residue's own candidate fired after the resume: the @S search the park carried for coldOrphanInner's
       `state.note` sink (open only while a drive of that nested body stands) resumed, its payload crossed as hex
       (park_unhex), its sink class was re-bound by name (solve_resume_candidate), and its breakout executed at the
       sink. The sink is reached only by a drive of a body no act calls, so a fire there is counted on the parked
       record (`firedUnderNoAct`) and is no PoC; that count is this session's, since no park record carries it. */
    int cold_fired = s_field(js, "eval", "{state}.note", ",\"resumed\":") &&
                     s_num(js, "eval", "{state}.note", "resumed") > 0 &&
                     s_field(js, "eval", "{state}.note", ",\"firedUnderNoAct\":") &&
                     s_num(js, "eval", "{state}.note", "firedUnderNoAct") > 0;
    const char *nwiso_why = NULL;
 int nwiso_iso = 1;
    fold_row(&nwiso_iso, &nwiso_why, !strstr(js, "\"/api/nwiso/t-sees-f\""),
             "the TRUE arm read back an expando the FALSE arm wrote: `/api/nwiso/t-sees-f` is in this run's "
             "records, so a write to `#nwisoel` crossed a fork boundary PAGE-OBSERVABLY. That record is "
             "itself proof both arms reached the statement, so this is a scored leak and not a reading about "
             "the schedule. §State-isolation's skip is decided on the AGE of the object written (cow.c's "
             "`JS_ObjFlowGen(obj) > d->fork_gen`) and core/dom/node.c's identity table hands ONE wrapper to "
             "both arms with no property write for a hook to see: check that `node_wrap` still mints inside "
             "its `JS_SetFlowGen` baseline bracket");
    fold_row(&nwiso_iso, &nwiso_why, !strstr(js, "\"/api/nwiso/f-sees-t\""),
             "the FALSE arm read back an expando the TRUE arm wrote: `/api/nwiso/f-sees-t` is in this run's "
             "records. The two directions are separate clauses because they are separate observations — one "
             "arm leaking and both arms leaking are different facts about which world minted the wrapper, "
             "and a folded row would name neither");
    /* The memory rows. The park session's: the arms reached the read-back, and every value each arm read is its
       own byte, none of the sibling's, and the pre-fork byte; a leaked chunk shows as a `v` holding the other
       arm's byte. The resume session's: the in-flight reply lands only after the park, and its reaction
       (`/api/wmem/r`, the TRUE arm's) reads the memory a resumed member holds, restored or replayed. */
    const char *wmem_why = NULL, *wmem_res_why = NULL;
    int wmem_iso = 1, wmem_res_ok = 1;
    fold_row(&wmem_iso, &wmem_why,
             param_value_count(js, "/api/wmem/t", "v") + param_value_count(js, "/api/wmem/f", "v") > 0,
             "neither arm reached the WebAssembly memory read-back: there is no /api/wmem record, so the clauses "
             "below are about the schedule and not about the memory's chunks");
    fold_row(&wmem_iso, &wmem_why,
             param_value_count_of(js, "/api/wmem/t", "v", "A65B0C7") == param_value_count(js, "/api/wmem/t", "v"),
             "the TRUE arm read a WebAssembly memory other than its own: a /api/wmem/t value is not A65B0C7, so "
             "its chunk carried the FALSE arm's byte at 200, lost its own at 100, or lost the pre-fork one at "
             "300. core/wasm/linear_memory.c's wasm_memory_store captures each chunk through "
             "cow_capture_host_record before it writes");
    fold_row(&wmem_iso, &wmem_why,
             param_value_count_of(js, "/api/wmem/f", "v", "A0B80C7") == param_value_count(js, "/api/wmem/f", "v"),
             "the FALSE arm read a WebAssembly memory other than its own: a /api/wmem/f value is not A0B80C7");
    fold_row(&wmem_res_ok, &wmem_res_why, param_value_count(js, "/api/wmem/r", "v") > 0,
             "no timeline ran the in-flight reply's reaction: there is no /api/wmem/r record, so no resumed member "
             "of the TRUE arm took the reply the zone held across the park");
    for (int k = 0; k < 2; k++)
        fold_row(k ? &wmem_res_ok : &wmem_iso, k ? &wmem_res_why : &wmem_why,
                 param_value_count_of(js, "/api/wmem/r", "v", "A65B0C7") == param_value_count(js, "/api/wmem/r", "v"),
                 "a resumed TRUE-arm member's WebAssembly memory is not the one its timeline wrote: a /api/wmem/r "
                 "value is not A65B0C7, so the memory a restored member carried across the park (cold.c's born and "
                 "heap records) or a replay rebuilt lost a byte or took the FALSE arm's");
    /* The store rows, one per record kind: both arms reached the read-back, and each read its own records and the
       pre-fork ones, none of the sibling's. A record the store writes without capturing it shows as a `p` value
       of the arm that ran second holding the first arm's write. */
    static const struct { const char *name, *param, *t, *f, *what; } WSTORE[] = {
        { "wstore-global", "g", "65.0", "0.80", "an arm read the other arm's global value: store.c's wasm_global_set "
          "captures the global's record before it writes" },
        { "wstore-table", "t", "66.4.5", "0.81.3", "an arm read the other arm's table element or size: "
          "reference_vector.c's wasm_refs_set captures the chunk and wasm_refs_grow the length" },
        { "wstore-elem", "e", "0.2", "2.0", "an arm read the other arm's element segment drop: reference_vector.c's "
          "wasm_refs_drop captures the length" },
        { "wstore-data", "d", "0.3", "3.0", "an arm read the other arm's data segment drop: store.c's wasm_data_drop "
          "captures the segment's record" },
        { "wstore-memory", "m", "67.0", "0.82", "an arm read the other arm's memory byte beside its store writes: "
          "linear_memory.c's wasm_memory_store captures the chunk" },
        { "wstore-append", "n", "3.68", "3.83", "an arm read the other arm's appended global or a count past its "
          "own: store.c's list_append captures the count and the new entry" },
    };
    int wstore_ok[COUNTOF(WSTORE)];
    const char *wstore_why[COUNTOF(WSTORE)];
    for (size_t k = 0; k < COUNTOF(WSTORE); k++) {
        wstore_ok[k] = 1;
        wstore_why[k] = NULL;
        fold_row(&wstore_ok[k], &wstore_why[k],
                 param_value_count(js, "/api/wstore/t", WSTORE[k].param) > 0
                 && param_value_count(js, "/api/wstore/f", WSTORE[k].param) > 0,
                 "an arm did not reach the WebAssembly store read-back: /api/wstore/t or /api/wstore/f has no "
                 "record, so the clauses below are about the schedule and not about the store");
        fold_row(&wstore_ok[k], &wstore_why[k],
                 param_value_count_of(js, "/api/wstore/t", WSTORE[k].param, WSTORE[k].t)
                 == param_value_count(js, "/api/wstore/t", WSTORE[k].param),
                 WSTORE[k].what);
        fold_row(&wstore_ok[k], &wstore_why[k],
                 param_value_count_of(js, "/api/wstore/f", WSTORE[k].param, WSTORE[k].f)
                 == param_value_count(js, "/api/wstore/f", WSTORE[k].param),
                 WSTORE[k].what);
    }
    /* The instantiation rows: the start function's memory.grow forked, and each outcome's flow read back its own
       memory, the success's 1 at byte 0 and a second page, the assumption's 255 and no second page. The
       assumption's arm is priced behind the observed world, so whether it is served before the park moment is
       the schedule's: the park session asks that it reached the read-back or stands in the residue. The resume
       asks what a resumed instance answers: the in-flight reply lands only after the park, and its reaction
       (`/api/winst/r`) reads the memory of a timeline on the assumption again, which must be what it read at the
       instantiation, whether the member restored or replayed. */
    const char *winst_why = NULL, *winst_res_why = NULL;
    int winst_ok = 1, winst_res_ok = 1;
    fold_row(&winst_ok, &winst_why, param_value_count_of(js, "/api/winst/g", "v", "1.0") > 0,
             "the grow's success arm did not reach the read-back: no /api/winst/g value is 1.0, so the instantiation "
             "did not complete (core/wasm/wasm_js.c's machine) or its start function's grow did not succeed");
    fold_row(&winst_ok, &winst_why,
             param_value_count_of(js, "/api/winst/g", "v", "255.-1") > 0 || g_moment_grow_assumed > 0,
             "the grow's assumption arm neither reached the read-back (no /api/winst/g value is 255.-1) nor stood in "
             "the residue (no exploring member at the park moment took the memory.grow against its example), so the "
             "machine's INST_CHOOSE did not fork the outcome through step_fork_run");
    fold_row(&winst_res_ok, &winst_res_why, param_value_count_of(js, "/api/winst/r", "v", "255.-1_255.-1") > 0,
             g_resume_grow_assumed > 0
                 ? "a restoring member stood on the grow's assumption at the first consultation and no /api/winst/r "
                   "value is 255.-1_255.-1: no timeline on that arm ran the in-flight reply's reaction, or the memory "
                   "it read there is not the one it held at the instantiation"
                 : "no restoring member stood on the grow's assumption at the first consultation and no /api/winst/r "
                   "value is 255.-1_255.-1: the residue held no such member, or none restored and no replay ran the "
                   "in-flight reply's reaction");
    for (int k = 0; k < 2; k++) {
        int *ok = k ? &winst_res_ok : &winst_ok;
        const char **why = k ? &winst_res_why : &winst_why;

        fold_row(ok, why,
                 param_value_count_of(js, "/api/winst/g", "v", "1.0")
                         + param_value_count_of(js, "/api/winst/g", "v", "255.-1")
                     == param_value_count(js, "/api/winst/g", "v"),
                 "an arm read a memory other than its outcome's: a /api/winst/g value is neither 1.0 nor 255.-1");
        fold_row(ok, why,
                 param_value_count_of(js, "/api/winst/r", "v", "1.0_1.0")
                         + param_value_count_of(js, "/api/winst/r", "v", "255.-1_255.-1")
                     == param_value_count(js, "/api/winst/r", "v"),
                 "an instance's memory at the in-flight reply's reaction is not the one its timeline read at the "
                 "instantiation: a /api/winst/r value is neither 1.0_1.0 nor 255.-1_255.-1");
    }
    /* The error objects row: each refusal reached JS as its own class, an Error and not a TypeError. */
    const char *werr_why = NULL;
    int werr_ok = 1;
    fold_row(&werr_ok, &werr_why, param_value_count(js, "/api/werr/g", "v") > 0,
             "no arm reached the WebAssembly error read-back: there is no /api/werr/g record");
    fold_row(&werr_ok, &werr_why,
             param_value_count_of(js, "/api/werr/g", "v", "CompileError.true.false_RuntimeError.true.false")
             == param_value_count(js, "/api/werr/g", "v"),
             "a WebAssembly refusal or trap reached JavaScript as another class: a /api/werr/g value is not "
             "CompileError.true.false_RuntimeError.true.false, so core/wasm/wasm_js.c threw other than JS API "
             "§5.10's CompileError (an unknown binary version) or RuntimeError (unreachable in a start function)");
    const Probe rows[] = {
        /* THE TWO COLD SESSIONS. Their key is the @S sink whose candidate sessions are what makes a park write
           a 'c' record at all, so the row still names a statement of the document it runs over; the SESSION is
           what tells the two apart, because they run the SAME document and one is about what a park WROTE while
           the other is about what a resume REBUILT out of it. */
        /* THE REACHABILITY LADDER FIRST, LOWEST RUNG FIRST — read these in order and the lowest 0 is the
           localisation, which is asserted where they are computed and not merely promised here. The three
           `park-moment-*` rows between `park-residue` and `park-moment` are SIBLINGS: they are the facts the
           moment is a conjunction of, so none implies another and the ladder resumes at `park-moment`. */
        { "park-asked", cold_park_asked, "state.code", SESS_PARK, park_asked_why },
        { "park-residue", cold_park_residue, "state.code", SESS_PARK, park_residue_why,
          .gate = "park-asked" },
        { "park-moment-deep", cold_park_mom_deep, "state.code", SESS_PARK, park_mom_deep_why,
          .gate = "park-asked" },
        { "park-moment-orphan", cold_park_mom_orphan, "state.code", SESS_PARK, park_mom_orphan_why,
          .gate = "park-asked" },
        { "park-moment-commit", cold_park_mom_commit, "state.code", SESS_PARK, park_mom_commit_why,
          .gate = "park-asked" },
        { "park-moment-restorable", cold_park_mom_restorable, "state.code", SESS_PARK, park_mom_restorable_why,
          .gate = "park-asked" },
        { "park-moment", cold_park_moment, "state.code", SESS_PARK, park_moment_why,
          .gate = "park-residue" },
        { "park-wrote", cold_park_wrote, "state.code", SESS_PARK, .gate = "park-moment" },
        { "park-deep", cold_park_deep, "state.code", SESS_PARK, .gate = "park-wrote" },
        { "park-cand", cold_park_cand, "state.code", SESS_PARK, .gate = "park-wrote" },
        { "park-cross-replays", cold_park_cross_rp, "state.code", SESS_PARK, .gate = "park-wrote" },
        { "park-cross-slots", cold_park_cross_slots, "state.code", SESS_PARK, .gate = "park-wrote" },
        { "park-cross-pins", cold_park_cross_pins, "state.code", SESS_PARK, .gate = "park-wrote" },
        { "park-cross-register", cold_park_cross_reg, "state.code", SESS_PARK, .gate = "park-wrote" },
        { "park-cross-hostrec", cold_park_cross_hostrec, "state.code", SESS_PARK, .gate = "park-wrote" },
        { "park-cross-map", cold_park_cross_map, "cmap.delete", SESS_PARK, .gate = "park-wrote" },
        { "park-cross-named", cold_park_cross_named, "coldNameT", SESS_PARK, .gate = "park-wrote" },
        { "park-cross-memory", cold_park_cross_memory, "wasmMemoryNew(1)", SESS_PARK, .gate = "park-wrote" },
        { "park-cross-store", cold_park_cross_store, "wasmStoreNew()", SESS_PARK, .gate = "park-wrote" },
        { "park-cross-restorable", cold_park_cross_restorable, "state.code", SESS_PARK, .gate = "park-wrote" },
        { "park-scripts", cold_park_scripts, "state.code", SESS_PARK, .gate = "park-wrote" },
        { "resumed", cold_resumed_any, "state.code", SESS_RESUME_EITHER },
        { "resumed-segs", cold_resumed_segs, "state.code", SESS_RESUME_EITHER, .gate = "resumed" },
        { "resumed-same-build", cold_resumed_same, "state.code", SESS_RESUME_SAME, .gate = "resumed" },
        { "resumed-other-build", cold_resumed_other, "state.code", SESS_RESUME_OTHER, .gate = "resumed" },
        { "resumed-writer-record", cold_resumed_writer, "state.code", SESS_RESUME_SAME, .gate = "resumed-same-build" },
        { "resumed-cross-slots", cold_resumed_cross_slots, "state.code", SESS_RESUME_SAME,
          .gate = "resumed-same-build" },
        { "resumed-cross-deltas", cold_resumed_cross_deltas, "state.code", SESS_RESUME_SAME,
          .gate = "resumed-cross-slots" },
        { "resumed-cross-pins", cold_resumed_cross_pins, "state.code", SESS_RESUME_SAME, .gate = "resumed-same-build" },
        { "resumed-cross-register", cold_resumed_cross_reg, "state.code", SESS_RESUME_SAME,
          .gate = "resumed-same-build" },
        { "resumed-cand", cold_resumed_cand, "state.code", SESS_RESUME_EITHER, .gate = "resumed" },
        { "resumed-fired", cold_fired, "state.note", SESS_RESUME_EITHER,
          "the residue's `state.note` candidate did not resume or its breakout did not execute after the resume: "
          "its @S record's `resumed` and `firedUnderNoAct` say which, and `search` where it stands",
          .gate = "resumed-cand" },
        /* THE 'o' ARM AT BOTH ENDS. Keyed on the uncalled function itself, because a key is a substring of the
           PROGRAM and this row is a statement about that function and nothing else. */
        { "park-orphan", cold_park_orphan, "coldOrphan", SESS_PARK, .gate = "park-wrote" },
        { "resumed-orphan", cold_res_orphan, "coldOrphan", SESS_RESUME_EITHER, .gate = "resumed" },
        { "resumed-orphan-met", cold_res_orphan_met, "coldOrphan", SESS_RESUME_EITHER,
          .gate = "resumed-orphan" },
        { "resumed-orphan-all", cold_res_orphan_all, "coldOrphan", SESS_RESUME_EITHER,
          .gate = "resumed-orphan" },
        { "resumed-orphan-at-record", cold_res_orphan_at, "coldOrphan", SESS_RESUME_EITHER,
          .gate = "resumed-orphan-met" },
        { "park-counters", cold_park_counters, "state.code", SESS_PARK, .gate = "park-wrote" },
        { "resumed-stand-series", cold_res_stand, "state.code", SESS_RESUME_EITHER, .gate = "resumed" },
        { "resumed-whole-same", cold_res_whole, "/api/cold/after", SESS_RESUME_SAME, whole_why, .gate = "resumed" },
        { "resumed-inflight-awaited", cold_res_late, "/api/cold/inflight", SESS_RESUME_SAME,
          "no restored member's register record was in flight at the park and answered from the send the zone kept, "
          "or one was tracked again, so the zone is asked for it in this session too", .gate = "resumed" },
        { "repark-stubs", cold_repark_stubs, "state.code", SESS_REPARK,
          "the re-park's frontier held no restoring stub or no unwritten stub at its first consultation, so the "
          "park of a stub is not exercised" },
        { "repark-wrote", cold_repark_wrote, "state.code", SESS_REPARK,
          "the re-park wrote no document, or wrote another number of members than the session resumed",
          .gate = "repark-stubs" },
        { "whole-tagged", cold_whole_tagged, "state.code", SESS_WHOLE,
          "the run never reached the park moment, so no member was tagged and nothing is compared" },
        { "whole-emitted", cold_whole_emits, "/api/cold/after", SESS_WHOLE,
          "no member standing at the park moment parked a request after it", .gate = "whole-tagged" },
        /* KEYED ON THE FORK, because that is the program text these two statements are about. A peer's question
           is asked by the host and no document contains it — but what makes the hand-back a mechanism rather
           than a single free() is that ONE question is held by MANY timelines, and this is the line that makes
           this document have many. */
        /* THE 'w' ARM AT BOTH ENDS. Keyed on the fork for the reason the two rows below it are: a peer's
           segment is carried by the TIMELINES of this document, so the line that makes this document have more
           than one is the statement these rows are about. */
        { "park-world", cold_park_world, "cfg.admin", SESS_PARK, .gate = "park-wrote" },
        { "resumed-world", cold_resumed_world, "cfg.admin", SESS_RESUME_EITHER, .gate = "resumed" },
        /* THE 'r' ARM AT BOTH ENDS, KEYED ON THE FORK for the 'w' pair's reason exactly: a commitment is
           carried by the TIMELINES of this document — engine_route attaches a peer's record to every one of
           them — so the line that makes this document have more than one is the statement these rows are
           about. */
        { "park-commit", cold_park_commit, "cfg.admin", SESS_PARK, .gate = "park-wrote" },
        { "resumed-commit", cold_resumed_commit, "cfg.admin", SESS_RESUME_EITHER, .gate = "resumed" },
        /* THE LADDER, LOWEST RUNG FIRST — read them in this order and the lowest 0 is the answer. */
        { "park-remoteop-arrived", cold_park_remoteop_arrived, "cfg.admin", SESS_PARK, remoteop_arrived_why },
        { "park-remoteop-attached", cold_park_remoteop_attached, "cfg.admin", SESS_PARK,
          remoteop_attached_why, .gate = "park-remoteop-arrived" },
        { "park-remoteop-asked", cold_park_remoteop_asked, "cfg.admin", SESS_PARK, remoteop_asked_why,
          .gate = "park-remoteop-attached" },
        { "park-remoteop-many", cold_park_remoteop_many, "cfg.admin", SESS_PARK, remoteop_many_why,
          .gate = "park-remoteop-asked" },
        { "park-remoteop-once", cold_park_remoteop_once, "cfg.admin", SESS_PARK, remoteop_once_why },
        { "park-remoteop", cold_park_remoteop, "cfg.admin", SESS_PARK, remoteop_why,
          cold_park_remoteop_unaskable },
        /* §State-isolation OVER THE EDGE THE DELTA CANNOT SEE — ONE CLAIM AND TWO ANSWERS, for the reason
           `park-world`/`resumed-world` are two: the sessions run the SAME document and either may be the one
           that reaches the statement, so a row in only one of them would report nothing on the runs where
           the other arrived. They share one boolean because they assert one property of one statement; what
           differs is which run answered it. Keyed on `nwisoel`, the element the statement is about, which
           HTML_COLD alone names. */
        { "nwiso-park", nwiso_iso, "nwisoel", SESS_PARK, nwiso_why },
        { "nwiso-resume", nwiso_iso, "nwisoel", SESS_RESUME_EITHER, nwiso_why },
        { "wmem-park", wmem_iso, "wasmMemoryStore", SESS_PARK, wmem_why },
        { "wmem-resume", wmem_res_ok, "wasmMemoryStore", SESS_RESUME_EITHER, wmem_res_why },
        { WSTORE[0].name, wstore_ok[0], "wasmStoreOp", SESS_PARK, wstore_why[0] },
        { WSTORE[1].name, wstore_ok[1], "wasmStoreOp", SESS_PARK, wstore_why[1] },
        { WSTORE[2].name, wstore_ok[2], "wasmStoreOp", SESS_PARK, wstore_why[2] },
        { WSTORE[3].name, wstore_ok[3], "wasmStoreOp", SESS_PARK, wstore_why[3] },
        { WSTORE[4].name, wstore_ok[4], "wasmStoreOp", SESS_PARK, wstore_why[4] },
        { WSTORE[5].name, wstore_ok[5], "wasmStoreOp", SESS_PARK, wstore_why[5] },
        { "winst-park", winst_ok, "wasmInstantiator", SESS_PARK, winst_why },
        { "winst-resume", winst_res_ok, "/api/winst/r", SESS_RESUME_EITHER, winst_res_why },
        { "werr-park", werr_ok, "werr(", SESS_PARK, werr_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_park_resume);

/* The page's host holds the zone's sends of its in-flight request, whose replies land after the park moment:
   the park session holds each line it is shown (main keeps what it still holds at its end beside the store),
   the whole run answers what it holds once its moment is latched, and a resume sends every bill line it is
   shown, which `resent` counts. */
#define TF_COLD_LATE_URL "https://x.test/api/cold/inflight"

static int tf_cold_late_holds(const char *line);

static int tf_cold_late_hold(const char *abs, const char *line) {
    if (strncmp(abs, TF_COLD_LATE_URL, strlen(TF_COLD_LATE_URL))) return 0;
    DCHECK(g_sess != SESS_EXPLORE, "an exploring document asked for HTML_COLD's in-flight request");
    g_tf_late.shown++;
    if (tf_resuming() || g_sess == SESS_REPARK) {
        g_tf_late.resent++;
        return 0;
    }
    if (tf_cold_late_holds(line)) return 1;
    CHECK(g_tf_late.n < TF_COLD_LATE_CAP, "the fixture holds more in-flight lines than HTML_COLD can ask");
    g_tf_late.line[g_tf_late.n] = strdup(line);
    g_tf_late.abs[g_tf_late.n] = strdup(abs);
    CHECK(g_tf_late.line[g_tf_late.n] && g_tf_late.abs[g_tf_late.n], "the fixture could not hold an in-flight line");
    g_tf_late.n++;
    return 1;
}

static int tf_cold_late_holds(const char *line) {
    for (int i = 0; i < g_tf_late.n; i++)
        if (tf_line_same_request(line, g_tf_late.line[i])) return 1;
    return 0;
}

/* The whole run's replies to what it held, written at the first payment after its park moment. */
static int tf_cold_late_pay(JSContext *ctx) {
    int filled = 0;

    if (g_sess != SESS_WHOLE || !fixture_cold_moment_met()) return 0;
    for (int i = 0; i < g_tf_late.n; i++) {
        filled += tf_cold_late_answer(ctx, g_tf_late.line[i], g_tf_late.abs[i]);
        g_tf_late.paid++;
        free(g_tf_late.line[i]);
        free(g_tf_late.abs[i]);
    }
    g_tf_late.n = 0;
    return filled;
}

static int cold_hold(const TfAsk *a) { return tf_cold_late_hold(a->abs, a->line); }

TF_HOST(cold, .docs = TF_HOST_DOCS("cold"), .hold = cold_hold, .holds = tf_cold_late_holds,
        .pay = tf_cold_late_pay);
