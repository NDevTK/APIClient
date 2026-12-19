#include "test_forced_rows.h"

/* The row of the `csident` document (fixture/csident.h): getAll's two cookie values are two sources, so the
   observed run answers Chrome's csone and cstwo and each value's other world is its own. */
static void probes_csident(const char *js, Probe *tab, int *n) {
    const char *why = NULL; int tt = 1;
    fold_row(&tt, &why, !!strstr(js, "\"/api/csident\""),
             "NOT REACHED: there is no /api/csident record, so getAll over two stored cookies aborted or never "
             "settled");
    fold_row(&tt, &why, !!strstr(js, "\"csone\"") && !!strstr(js, "\"cstwo\""),
             "the /api/csident record does not carry Chrome's csone and cstwo: a cookie's value did not answer "
             "its own observed example");
    fold_row(&tt, &why, !!strstr(js, "\"csother\""),
             "the /api/csident record has no csother world: a stored cookie's value is not application state "
             "the page's branch forks over");
    const Probe rows[] = { { "csident", tt, "'csa=1'", SESS_EXPLORE, why } };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_csident);
