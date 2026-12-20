#include "test_forced_rows.h"

/* The rows of the `intrname` document (fixture/intrname.h): the decisions over intrinsics made at realm setup
   are keyed, so both arms of each run. */
static void probes_intrname(const char *js, Probe *tab, int *n) {
    const char *why = NULL; int tt = 1;
    fold_row(&tt, &why, param_value_is(js, "/api/intrname", "te", "1"),
             "no /api/intrname?te=1 record: the arm where the unknown is a TypeError did not run");
    fold_row(&tt, &why, param_value_is(js, "/api/intrname", "te", "0"),
             "no /api/intrname?te=0 record: the arm where the unknown is no TypeError did not run");
    const char *uwhy = NULL; int ut = 1;
    fold_row(&ut, &uwhy, !!strstr(js, "\"/api/intrname-url\""),
             "no /api/intrname-url record: the composed URL's origin comparison did not reach the fetch");
    const char *pwhy = NULL; int pt = 1;
    fold_row(&pt, &pwhy, param_value_is(js, "/api/intrname-proxy", "rev", "1"),
             "no /api/intrname-proxy?rev=1 record: the arm where the unknown is Proxy.revocable did not run");
    fold_row(&pt, &pwhy, param_value_is(js, "/api/intrname-proxy", "rev", "0"),
             "no /api/intrname-proxy?rev=0 record: the arm where the unknown is another value did not run");
    const char *lwhy = NULL; int lt = 1;
    fold_row(&lt, &lwhy, param_value_is(js, "/api/intrname-loc", "loc", "1"),
             "no /api/intrname-loc?loc=1 record: the arm where the unknown is the Window's Location did not run");
    fold_row(&lt, &lwhy, param_value_is(js, "/api/intrname-loc", "loc", "0"),
             "no /api/intrname-loc?loc=0 record: the arm where the unknown is another value did not run");
    const Probe rows[] = {
        { "intrname-error", tt, "/api/intrname", SESS_EXPLORE, why },
        { "intrname-url", ut, "/api/intrname-url", SESS_EXPLORE, uwhy },
        { "intrname-proxy", pt, "/api/intrname-proxy", SESS_EXPLORE, pwhy },
        { "intrname-loc", lt, "/api/intrname-loc", SESS_EXPLORE, lwhy },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_intrname);
