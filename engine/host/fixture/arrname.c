#include "test_forced_rows.h"

/* The rows of the `arrname` document (fixture/arrname.h): an unknown reduced over `[]` and then enumerated
   reaches its fetch, and the world where the stored record holds no member reports no keys. */
static void probes_arrname(const char *js, Probe *tab, int *n) {
    const char *why = NULL; int tt = 1;
    fold_row(&tt, &why, !!strstr(js, "\"/api/arrname\""),
             "NOT REACHED: there is no /api/arrname record, so the document aborted enumerating the reduction");
    fold_row(&tt, &why, param_value_is(js, "/api/arrname", "n", "0"),
             "no /api/arrname?n=0 record: the arm where the reduction's result holds no own member did not run");
    const Probe rows[] = {
        { "arrname", tt, "/api/arrname", SESS_EXPLORE, why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_arrname);
