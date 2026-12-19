#include "test_forced_rows.h"

/* The rows of the `forkenum` document (fixture/forkenum.h): a loop whose body forks at every key lists each key
   once in every world, for each of the three accumulators; the control value a-a shows the check sees a repeat. */
static void probes_forkenum(const char *js, Probe *tab, int *n) {
    static const char *const acc[3] = { "/api/forkenum-p", "/api/forkenum-s", "/api/forkenum-o" };
    static const char *const rown[3] = { "forkenum-forin-array", "forkenum-forin-string", "forkenum-forof-array" };
    const char *why[3] = { NULL, NULL, NULL };
    int tt[3] = { 1, 1, 1 }, nv, i, ctl = param_values_repeating(js, "/api/forkenum-ctl", "k", &nv) == 1 && nv == 1;
    Probe rows[3];

    for (i = 0; i < 3; i++) {
        int reps = param_values_repeating(js, acc[i], "k", &nv);

        fold_row(&tt[i], &why[i], ctl, "the control value a-a did not read as one repeat, so the check is blind");
        fold_row(&tt[i], &why[i], nv > 1 && param_value_is(js, acc[i], "k", "a-b-c"),
                 "NOT REACHED: fewer than two worlds' values, or none listed Chrome's a-b-c");
        fold_row(&tt[i], &why[i], reps == 0, "a world listed one key twice in one loop");
        rows[i] = (Probe){ rown[i], tt[i], acc[i], SESS_EXPLORE, why[i] };
    }
    probes_append(tab, n, rows, 3);
}

TF_ROWS(probes_forkenum);
