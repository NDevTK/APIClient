#include "test_forced_rows.h"

/* The rows of the `xhrcred` document (fixture/xhrcred.h): XHR §3.5.1 open() completes over credentials read
   from a reply, and the request it opened is on the surface. */
static void probes_xhrcred(const char *js, Probe *tab, int *n) {
    const char *o_why = NULL, *r_why = NULL;
    int o_tt = 1, r_tt = 1;

    fold_row(&o_tt, &o_why, !!strstr(js, "\"/api/xhrcred-opened\""),
             "NOT REACHED: there is no /api/xhrcred-opened record, so open() never returned over the reply's "
             "credentials");
    fold_row(&r_tt, &r_why, !!strstr(js, "/api/xhrcred-data"),
             "no record names /api/xhrcred-data, so the request open() built from the reply's credentials never "
             "reached the surface");
    const Probe rows[] = {
        { "xhrcred-opened", o_tt, "/api/xhrcred-opened", SESS_EXPLORE, o_why },
        { "xhrcred-request", r_tt, "/api/xhrcred-data", SESS_EXPLORE, r_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_xhrcred);
