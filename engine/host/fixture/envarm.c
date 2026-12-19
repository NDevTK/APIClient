#include "test_forced_rows.h"

/* The rows of the `envarm` document. The branch over Math.random() keeps its example's arm on the running flow and
   prices the other (solver/decide.c's dec_subject_environment), so the example's world, which throws before it
   has served its timer's code the price, reaches its timer's throw first; which arm that is, is read off the
   grades, since the example is the engine's. The branch over window.name runs both arms at no price. */
static void probes_envarm(const char *js, Probe *tab, int *n) {
    int lo_ex = emitted_record_graded_has(js, "/api/envarm", "derived", "envLO");
    int hi_ex = emitted_record_graded_has(js, "/api/envarm", "derived", "envHI");
    const TfErrEdges *ex = tf_err_edges(lo_ex ? "envBOOMenvLO" : "envBOOMenvHI");
    const TfErrEdges *other = tf_err_edges(lo_ex ? "envBOOMenvHI" : "envBOOMenvLO");
    const char *ord_why = NULL; int ord_tt = 1;
    const char *atk_why = NULL; int atk_tt = 1;

    fold_row(&ord_tt, &ord_why,
             emitted_record_graded_has(js, "/api/envarm", "forced", lo_ex ? "envHI" : "envLO") && lo_ex != hi_ex,
             "NOT REACHED: /api/envarm does not stand at exactly one derived arm and the other forced, so the "
             "branch over Math.random() did not run both arms against one example");
    fold_row(&ord_tt, &ord_why, lo_ex,
             "the example's arm is not `envLO`, the arm that works before its throw — without that the example's "
             "world throws first whether or not the other arm is priced, so the order below tests nothing");
    fold_row(&ord_tt, &ord_why, ex->first > 0 && other->first > 0,
             "the stream did not announce both arms' timer throws, so neither world's order can be read");
    fold_row(&ord_tt, &ord_why, ex->first < other->first,
             "the arm against Math.random()'s example announced its throw before the example's arm — that arm is "
             "priced as an assumption, so the example's world keeps its timer's code while it has served it "
             "less than the price, and throws within that");
    fold_row(&atk_tt, &atk_why,
             emitted_record_graded_has(js, "/api/envatk", "derived", "envPLAIN") &&
                 emitted_record_graded_has(js, "/api/envatk", "forced", "envNAMED"),
             "/api/envatk does not stand at both arms of the branch over window.name — an attacker source's arms "
             "cost nothing and both run");
    const Probe rows[] = {
        { "env-example-first", ord_tt, "envBOOM", SESS_EXPLORE, ord_why },
        { "env-attacker-arms", atk_tt, "envNAMED", SESS_EXPLORE, atk_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_envarm);
