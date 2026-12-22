#include "test_forced_rows.h"

/* The rows of the `hostarm` document (fixture/hostarm.h). */
static void probes_hostarm(const char *js, Probe *tab, int *n) {
    const TfErrEdges *obs = tf_err_edges("haBOOMhaOBS");
    const TfErrEdges *ls = tf_err_edges("haBOOMhaLS");
    const char *ord_why = NULL; int ord_tt = 1;

    fold_row(&ord_tt, &ord_why,
             emitted_record_graded_has(js, "/api/haarm", "derived", "haOBS") &&
                 emitted_record_graded_has(js, "/api/haarm", "forced", "haLS"),
             "NOT REACHED: /api/haarm does not stand at the example's arm derived and the arm taking the absent "
             "key as present forced, so the branch did not run both arms against one example");
    fold_row(&ord_tt, &ord_why, obs->first > 0 && ls->first > 0,
             "the stream did not announce both worlds' throws, so their order cannot be read");
    fold_row(&ord_tt, &ord_why, obs->first < ls->first,
             "the priced world announced its throw before the example's world — the example's world spent its "
             "time painting, host work with no page frame standing, which serves no code site, so its optimism "
             "is unspent and it keeps the thread over a world resting on an assumption");
    const Probe rows[] = {
        { "host-example-first", ord_tt, "haBOOM", SESS_EXPLORE, ord_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_hostarm);
