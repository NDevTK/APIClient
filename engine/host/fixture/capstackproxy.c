#include "test_forced_rows.h"

/* The rows of the `capstackproxy` document (fixture/capstackproxy.h): Error.captureStackTrace's define ran the
   page's trap once and installed a non-enumerable string. */
static void probes_capstackproxy(const char *js, Probe *tab, int *n) {
    const char *d_why = NULL; int d_tt = 1;
    fold_row(&d_tt, &d_why, param_value_is(js, "/api/csp-define", "got", "3-string-false"),
             "no /api/csp-define?got=3-string-false record: Error.captureStackTrace's define did not run the "
             "page's defineProperty trap once and install a non-enumerable string");
    const Probe rows[] = {
        { "csp-define", d_tt, "/api/csp-define", SESS_EXPLORE, d_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_capstackproxy);
