#include "test_forced_rows.h"

/* The rows of the `freshrun` document (fixture/freshrun.h). */
static void probes_freshrun(const char *js, Probe *tab, int *n) {
    const TfErrEdges *obs = tf_err_edges("frBOOMfrOBS");
    const TfErrEdges *ls = tf_err_edges("frBOOMfrLS");
    const TfErrEdges *own = tf_err_edges("frBOOMfrOWN");
    const char *ord_why = NULL, *own_why = NULL; int ord_tt = 1, own_tt = 1;

    fold_row(&ord_tt, &ord_why,
             emitted_record_graded_has(js, "/api/frarm", "forced", "frOBS") &&
                 emitted_record_graded_has(js, "/api/frarm", "forced", "frLS"),
             "NOT REACHED: /api/frarm does not stand at both arms, the example's and the one taking the absent "
             "key as present, so the branch did not run both arms against one example");
    fold_row(&ord_tt, &ord_why, obs->first > 0 && ls->first > 0,
             "the stream did not announce both worlds' throws, so their order cannot be read");
    fold_row(&ord_tt, &ord_why, obs->first < ls->first,
             "the priced world announced its throw before the example's world — the example's world ran its forty "
             "functions while standing at the decision it was minted at, so their service lowered that site past "
             "the priced world's floor; a running member's stand follows it to the code it reaches");
    fold_row(&own_tt, &own_why, own->first > 0,
             "the page's own run did not reach its throw while the worlds behind the attacker arm ran");
    const Probe rows[] = {
        { "observed-own-run", own_tt, "frBOOM", SESS_EXPLORE, own_why },
        { "observed-fresh-code", ord_tt, "frBOOM", SESS_EXPLORE, ord_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_freshrun);
