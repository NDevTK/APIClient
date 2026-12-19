#include "test_forced_rows.h"

/* The rows of the `declinekey` document (fixture/declinekey.h). decline-key-own-sent: a refusal judged on the
   assumed arm's `forced` line, written after the page's own run parked on the same request, leaves the own
   run's park outstanding, so it is sent and the own run resumes on the reply unforced.
   decline-key-forced-fork: the assumed arm's park is refused and its failure arm runs, marked forced.
   decline-key-reverse-joins: an assumed arm parking on a request whose own-run send is in flight is answered
   by that one reply. */
static void probes_declinekey(const char *js, Probe *tab, int *n) {
    const char *own_why = NULL, *forced_why = NULL, *rev_why = NULL;
    int own_tt = 1, forced_tt = 1, rev_tt = 1;

    fold_row(&own_tt, &own_why, g_tf_dk.refusals == 1 && g_tf_dk.unforced_shown >= 1,
             "NOT REACHED: the refusal of /api/dkey's forced line was not written after a bill showed the pair "
             "with an unforced vector, so the own run's park did not join before the refusal landed");
    fold_row(&own_tt, &own_why,
             emitted_record_graded_has(js, "/api/dkey-own-got", "derived", "") ||
                 emitted_record_graded_has(js, "/api/dkey-own-got", "observed", ""),
             "no unforced /api/dkey-own-got: the refusal judged on the forced line was written onto the own "
             "run's park, whose vector that line never stated, so the own run became a forced failure arm and "
             "a waiting arm");
    fold_row(&own_tt, &own_why, g_tf_dk.answered == 1,
             "the own run's /api/dkey park was not listed again on an unforced line of its own and sent exactly "
             "once after the refusal");
    fold_row(&forced_tt, &forced_why, emitted_record_graded_has(js, "/api/dkey-forced-fail", "forced", ""),
             "no forced /api/dkey-forced-fail: the assumed arm's refused park forked no failure arm");
    fold_row(&forced_tt, &forced_why,
             !emitted_record_graded_has(js, "/api/dkey-own-fail", "derived", "") &&
                 !emitted_record_graded_has(js, "/api/dkey-own-fail", "observed", ""),
             "an unforced /api/dkey-own-fail: the own run's fetch rejected on a path nothing forced");
    fold_row(&rev_tt, &rev_why, g_tf_dk.rev_answered == 1 && g_tf_dk.rev_pre_at >= 0,
             "NOT REACHED: /api/dkrev was not answered exactly once with /api/dkrev-pre answered before, so the "
             "assumed arm's park did not join the own run's send while it was in flight");
    fold_row(&rev_tt, &rev_why,
             emitted_record_graded_has(js, "/api/dkrev-forced-got", "forced", "") &&
                 (emitted_record_graded_has(js, "/api/dkrev-own-got", "derived", "") ||
                  emitted_record_graded_has(js, "/api/dkrev-own-got", "observed", "")),
             "the one reply to /api/dkrev did not resume both the own run (unforced) and the assumed arm "
             "(forced)");
    const Probe rows[] = {
        { "decline-key-own-sent", own_tt, "/api/dkey", SESS_EXPLORE, own_why },
        { "decline-key-forced-fork", forced_tt, "/api/dkey", SESS_EXPLORE, forced_why },
        { "decline-key-reverse-joins", rev_tt, "/api/dkrev", SESS_EXPLORE, rev_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_declinekey);
