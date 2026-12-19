#include "test_forced_rows.h"

/* The rows of the `bigintunk` document (fixture/bigintunk.h): BigInt over each unknown returned. */
static void probes_bigintunk(const char *js, Probe *tab, int *n) {
    const char *a_why = NULL; int a_tt = 1;
    fold_row(&a_tt, &a_why, param_value_is(js, "/api/bigunk-absent", "w", "buRAN"),
             "no /api/bigunk-absent?w=buRAN record: BigInt over an absent global's unknown did not return a value");
    const char *c_why = NULL; int c_tt = 1;
    fold_row(&c_tt, &c_why, param_value_is(js, "/api/bigunk-clock", "w", "buRAN"),
             "no /api/bigunk-clock?w=buRAN record: BigInt over the clock's unknown did not return a value");
    const Probe rows[] = {
        { "bigunk-absent", a_tt, "/api/bigunk-absent", SESS_EXPLORE, a_why },
        { "bigunk-clock", c_tt, "/api/bigunk-clock", SESS_EXPLORE, c_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_bigintunk);
