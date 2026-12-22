#include "test_forced_rows.h"

/* The row of the `forkenumq` document (fixture/forkenumq.h): a for-in whose key collection forks, with no branch
   in its body, lists each key once in every world; the control value a-a shows the check sees a repeat. */
static void probes_forkenumq(const char *js, Probe *tab, int *n) {
    const char *why = NULL;
    int tt = 1, nv, ctl = param_values_repeating(js, "/api/forkenumq-ctl", "k", &nv) == nv && nv > 0;
    int reps = param_values_repeating(js, "/api/forkenumq-k", "k", &nv);
    Probe rows[1];

    fold_row(&tt, &why, ctl, "a record of the control value a-a did not read as a repeat, so the check is blind");
    fold_row(&tt, &why, nv > 1 && param_value_is(js, "/api/forkenumq-k", "k", "a-b-c"),
             "NOT REACHED: fewer than two worlds' values, or none listed Chrome's a-b-c");
    fold_row(&tt, &why, reps == 0, "a world listed one key twice in one loop");
    rows[0] = (Probe){ "forkenumq-forin", tt, "/api/forkenumq-k", SESS_EXPLORE, why };
    probes_append(tab, n, rows, 1);
}

TF_ROWS(probes_forkenumq);
