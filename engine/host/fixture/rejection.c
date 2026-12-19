#include "test_forced_rows.h"

/* The rows of the `rejection` document. */
static void probes_rejection(const char *js, Probe *tab, int *n) {
    const TfErrEdges *e_take = tf_err_edges("rejTAKEBACK");
    const TfErrEdges *e_mute = tf_err_edges("rejMUTE");
    const TfErrEdges *e_lapse = tf_err_edges("rejRELAPSE");
    const TfErrEdges *e_twice = tf_err_edges("rejTWICE");
    const TfErrEdges *e_none = tf_err_edges("rejNOHANDLER");
    /* (1) REPORTED AND THEN TAKEN BACK — the state the whole mechanism exists for. */
    const char *rejtake_why = NULL;
 int rejtake_tt = 1;
    fold_row(&rejtake_tt, &rejtake_why, e_take->stands >= 1,
             "§8.1.4.7 step 4.1.3 never REPORTED the rejection that is handled a task later: the stream "
             "announced no `rejTAKEBACK` at all, so there was nothing for §8.1.6.4 step 7.4 to take back and "
             "everything below this row is unconditioned. Either the chunk never ran, or the handler attached "
             "in the microtask ran BEFORE the notify task — which is `rejHANDLED`'s state and not this one");
    fold_row(&rejtake_tt, &rejtake_why, e_take->retracted >= 1,
             "§8.1.6.4 step 7.4 fired no CORRECTION for a pair the stream had announced: the report stands for "
             "the life of the run, which is the fabricated finding about a page that did nothing wrong that "
             "the retraction exists to remove");
    const char *rejtakedoc_why = NULL;
 int rejtakedoc_tt = 1;
    fold_row(&rejtakedoc_tt, &rejtakedoc_why, tf_err_listed(js, "pageErrorsRetracted", "rejTAKEBACK"),
             "the document does not name `rejTAKEBACK` in `pageErrorsRetracted` — `this engine named an error "
             "and withdrew it` and `the page raised nothing` are back to being the same absence");
    fold_row(&rejtakedoc_tt, &rejtakedoc_why, !tf_err_listed(js, "pageErrors", "rejTAKEBACK"),
             "the document still names `rejTAKEBACK` in `pageErrors` after every occurrence of it was taken "
             "back — the two arrays are DISJOINT by construction, so a message in both renders once under two "
             "opposite claims and the withdrawal did not reach the composer");
    /* (2) CANCELLED AND THEN HANDLED — the no-op arm, which is ROUTINE and spec-mandated. §8.1.4.7 step 4.1.3
       is gated on notCanceled while step 4.1.4's append is gated on [[PromiseIsHandled]] alone, so this
       promise is never reported AND is still appended, and step 7.4 fires for it. The retraction finds no
       standing occurrence and must mint nothing: a row here would say this engine had named an error it never
       named. THE EVENT IS THE PREMISE — without it `nothing was announced` is equally satisfied by a step 7.4
       that never ran, which is the other defect entirely. */
    const char *rejmute_why = NULL;
 int rejmute_tt = 1;
    fold_row(&rejmute_tt, &rejmute_why, param_value_is(js, "/api/rejmute", "v", "ismute"),
             "§8.1.6.4 step 7.4 did not fire `rejectionhandled` for a rejection the page CANCELLED: there is "
             "no /api/rejmute record carrying `ismute`. §8.1.4.7 step 4.1.4 appends on [[PromiseIsHandled]] "
             "alone, so preventDefault() does not exempt a promise from being owed one — an absence here is "
             "step 4.1.4 having inherited step 4.1.3's cancel gate, and the no-op retraction below is then "
             "asserting nothing");
    fold_row(&rejmute_tt, &rejmute_why, e_mute->stands == 0,
             "the stream ANNOUNCED a rejection whose `unhandledrejection` listener called preventDefault() — "
             "§8.1.4.7 step 4.1.3 reports only if notCanceled is true, so the page answered for this one and "
             "this engine must not have named it");
    fold_row(&rejmute_tt, &rejmute_why, e_mute->retracted == 0,
             "the stream printed a CORRECTION for a pair it never announced — a retraction that finds no "
             "standing occurrence is a no-op, and a correction here means solver/result.c minted a row on the "
             "retraction path and immediately withdrew it, which states that this engine named an error it "
             "never named");
    const char *rejmutedoc_why = NULL;
 int rejmutedoc_tt = 1;
    /* THE PREMISE IS FOLDED FIRST HERE TOO, AND ITS ABSENCE WAS THE SAME DEFECT ITS OWN SIBLING NAMES ONE
       PARAGRAPH UP. `rej-mute` folds `param_value_is(js, "/api/rejmute", "v", "ismute")` ahead of its
       negatives and says why — "THE EVENT IS THE PREMISE — without it `nothing was announced` is equally
       satisfied by a step 7.4 that never ran" — and this row, declared one line below it in the table and
       carrying the same two-negative shape over the DOCUMENT's two error arrays, carried no premise at all.
       That is CLAUDE.md §AND-THE-MIRROR-OF-THAT-IS-A-FIX-WHOSE-SITE-COUNT-IS-LARGER-THAN-ONE exactly: the
       argument was written down at the site that was fixed and not carried to the sibling, because the wrong
       spelling is the shorter one and reads as if it means what you want.
       MEASURED: at the first table of a native smoke — one unit of engine work, ZERO switches, ZERO jobs —
       this row read 1, so it had been publishing "the document does not name `rejMUTE` under two opposite
       claims" about a document no flow had composed a byte of.
       IT IS A FOLD AND NOT A `.reach`, because the premise here is a RECORD IN THE DOCUMENT rather than
       another row's boolean: `rej-mute` itself folds three more clauses about what the engine announced, so
       pointing at it would band this row whenever the engine announced WRONGLY — losing a statement on
       exactly the runs where it is a finding. The reach field names a row that is purely a reach witness;
       where there is none, the canonical spelling is `has_uid_param`'s, which this routes to. */
    fold_row(&rejmutedoc_tt, &rejmutedoc_why,
             param_value_is(js, "/api/rejmute", "v", "ismute"),
             "NOT REACHED: there is no /api/rejmute record carrying `ismute`, so §8.1.6.4 step 7.4 never "
             "fired for the cancelled rejection and the absence of `rejMUTE` from both error arrays is an "
             "artifact of the statement not running rather than an engine that correctly named nothing. That "
             "is the SCHEDULE and says nothing about what the composer did");
    fold_row(&rejmutedoc_tt, &rejmutedoc_why, !tf_err_listed(js, "pageErrors", "rejMUTE"),
             "the document names `rejMUTE` in `pageErrors` — a rejection §8.1.4.7 step 4.1.3 declined to "
             "report cannot stand in the console");
    fold_row(&rejmutedoc_tt, &rejmutedoc_why, !tf_err_listed(js, "pageErrorsRetracted", "rejMUTE"),
             "the document names `rejMUTE` in `pageErrorsRetracted` — the retraction had NOTHING to take back, "
             "so this row is the engine claiming to have withdrawn a report it never made");
    /* (3) REPORTED, TAKEN BACK, REPORTED AGAIN — the latch's RISING edge, which is required rather than
       optional: a correction is the stream's last word on a pair, and a pair that stands again has made that
       last word false. */
    const char *rejlapse_why = NULL;
 int rejlapse_tt = 1;
    fold_row(&rejlapse_tt, &rejlapse_why, e_lapse->retracted >= 1,
             "§8.1.6.4 step 7.4 never CORRECTED `rejRELAPSE`, so the run never reached the state this row is "
             "about — the rising edge is only asserted once a falling one has happened");
    fold_row(&rejlapse_tt, &rejlapse_why, e_lapse->stands > e_lapse->retracted,
             "the pair's latch did not RE-ANNOUNCE: `rejRELAPSE` was announced no more times than it was "
             "corrected, so the stream's last word on it is a withdrawal of a report that has since been made "
             "again. Asked as a RATIO because the flow count is the scheduler's answer — every flow that runs "
             "the statement announces once more than it corrects, so equality is the latch staying down");
    const char *rejlapsedoc_why = NULL;
 int rejlapsedoc_tt = 1;
    fold_row(&rejlapsedoc_tt, &rejlapsedoc_why, tf_err_listed(js, "pageErrors", "rejRELAPSE"),
             "the document does not name `rejRELAPSE` in `pageErrors` — the second rejection was never taken "
             "back, so a message with a STANDING occurrence is missing from the console");
    fold_row(&rejlapsedoc_tt, &rejlapsedoc_why, !tf_err_listed(js, "pageErrorsRetracted", "rejRELAPSE"),
             "the document names `rejRELAPSE` in BOTH arrays — `pageErrorsRetracted` carries only messages "
             "with no standing occurrence anywhere, so this is the disjointness the composer decides per "
             "MESSAGE having been decided per row instead");
    /* (4) TWO OCCURRENCES, ONE HANDLED — the row that says the COUNT is real rather than decorative. Before
       the row counted, a second occurrence of one pair was dropped at insert, so a single retraction would
       have erased the report belonging to the occurrence nobody handled. The retraction here must decrement
       to ONE and stop: no correction, and the message never leaves `pageErrors`. THE EVENT IS AGAIN THE
       PREMISE — `no correction was printed` is equally satisfied by a retraction that never ran. */
    const char *rejcount_why = NULL;
 int rejcount_tt = 1;
    fold_row(&rejcount_tt, &rejcount_why, param_value_is(js, "/api/rejtwice", "v", "istwice"),
             "§8.1.6.4 step 7.4 never fired for one of two identically-reasoned rejections: there is no "
             "/api/rejtwice record carrying `istwice`, so no retraction ran and the two clauses below are "
             "about arithmetic nothing performed");
    fold_row(&rejcount_tt, &rejcount_why, e_twice->stands >= 1,
             "the stream never announced `rejTWICE` at all, so the pair whose count is under test was never "
             "recorded");
    fold_row(&rejcount_tt, &rejcount_why, e_twice->retracted == 0,
             "a retraction of ONE of two standing occurrences printed a CORRECTION: the row still stands for "
             "the occurrence nobody handled, so the falling edge fired while the pair was still true. That is "
             "the report of the second rejection being withdrawn by the first one's handler — the erasure the "
             "occurrence count exists to make impossible");
    const char *rejcountdoc_why = NULL;
 int rejcountdoc_tt = 1;
    fold_row(&rejcountdoc_tt, &rejcountdoc_why, tf_err_listed(js, "pageErrors", "rejTWICE"),
             "the document dropped `rejTWICE` out of `pageErrors` after ONE of its two occurrences was taken "
             "back — the row was treated as a single fact and deleted, so the rejection nobody handled is no "
             "longer reported anywhere");
    fold_row(&rejcountdoc_tt, &rejcountdoc_why, !tf_err_listed(js, "pageErrorsRetracted", "rejTWICE"),
             "the document names `rejTWICE` in `pageErrorsRetracted` while an occurrence of it still stands — "
             "the two arrays are disjoint per MESSAGE, and a message that still went wrong belongs in the "
             "console");
    /* (5) AND THE CONTROL: NEVER HANDLED. It shares the stream signature of (4) — announced once, never
       corrected — and is told apart from it by (4)'s `rejectionhandled` premise. Without this row a
       retraction path that fired for EVERYTHING would go unseen at the one pair that is owed none. */
    const char *rejnone_why = NULL;
 int rejnone_tt = 1;
    fold_row(&rejnone_tt, &rejnone_why, e_none->stands >= 1,
             "the stream never announced `rejNOHANDLER` — the rejection nobody handles is the premise of every "
             "row above and this run did not make it");
    fold_row(&rejnone_tt, &rejnone_why, e_none->retracted == 0,
             "the stream CORRECTED a rejection nothing ever handled: §8.1.6.4 step 7.4 runs only for a promise "
             "whose [[PromiseIsHandled]] became true, so a correction here is the retraction path firing off "
             "some other pair's edge and taking a real report with it");
    fold_row(&rejnone_tt, &rejnone_why, !!strstr(js, "rejNOHANDLER"),
             "§8.1.4.7 the rejection nobody handled is not in the result document at all");
    fold_row(&rejnone_tt, &rejnone_why, !tf_err_listed(js, "pageErrorsRetracted", "rejNOHANDLER"),
             "the document names `rejNOHANDLER` in `pageErrorsRetracted` — nothing handled that rejection, so "
             "this engine is reporting that it withdrew a finding that is still true");
    const Probe rows[] = {
        /* §8.1.6.4 step 7.4's FOUR STATES, one row per state per ROUTE — see their computation for why the
           document and the stream each answer half of each state, and why the stream clauses are ratios. Keyed
           on the chunk that stages them, which is the statement these rows are about; the control below is
           keyed on its own chunk because a rejection nobody handles is a different statement. */
        { "rej-retract", rejtake_tt, "/chunk/rejretract.js", SESS_EXPLORE, rejtake_why },
        { "rej-retract-doc", rejtakedoc_tt, "/chunk/rejretract.js", SESS_EXPLORE, rejtakedoc_why },
        { "rej-mute", rejmute_tt, "/chunk/rejretract.js", SESS_EXPLORE, rejmute_why },
        { "rej-mute-doc", rejmutedoc_tt, "/chunk/rejretract.js", SESS_EXPLORE, rejmutedoc_why },
        { "rej-relapse", rejlapse_tt, "/chunk/rejretract.js", SESS_EXPLORE, rejlapse_why },
        { "rej-relapse-doc", rejlapsedoc_tt, "/chunk/rejretract.js", SESS_EXPLORE, rejlapsedoc_why },
        { "rej-count", rejcount_tt, "/chunk/rejretract.js", SESS_EXPLORE, rejcount_why },
        { "rej-count-doc", rejcountdoc_tt, "/chunk/rejretract.js", SESS_EXPLORE, rejcountdoc_why },
        { "rej-nohandler", rejnone_tt, "/chunk/rejthrow.js", SESS_EXPLORE, rejnone_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_rejection);
