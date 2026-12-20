#include "test_forced_rows.h"

/* The rows of the `fdvalue` document (fixture/fdvalue.h): each of its four overload resolutions answered 1. */
static void probes_fdvalue(const char *js, Probe *tab, int *n) {
    const char *why = NULL; int tt = 1;
    fold_row(&tt, &why, param_value_is(js, "/api/fdvalue", "r", "1111"),
             "no /api/fdvalue?r=1111 record: a FormData value took the wrong §3.6 entry (the digits are the "
             "callable's source text, the three-argument TypeError, the File and the object's toString)");
    const Probe rows[] = {
        { "fdvalue", tt, "/api/fdvalue", SESS_EXPLORE, why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_fdvalue);
