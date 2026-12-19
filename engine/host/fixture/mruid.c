#include "test_forced_rows.h"

/* The rows of the `mruid` document (fixture/mruid.h): Number's toString derives over an unknown receiver. */
static void probes_mruid(const char *js, Probe *tab, int *n) {
    const char *u_why = NULL; int u_tt = 1;
    fold_row(&u_tt, &u_why, param_value_is(js, "/api/mru-built", "n", "2"),
             "no /api/mru-built?n=2 record: core-js's uncurried Number.prototype.toString over an unknown receiver "
             "threw, or its two uids keyed one property");
    const Probe rows[] = { { "mru-built", u_tt, "/api/mru-built", SESS_EXPLORE, u_why } };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_mruid);
