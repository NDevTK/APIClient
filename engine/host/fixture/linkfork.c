#include "test_forced_rows.h"

static void probes_linkfork(const char *js, Probe *tab, int *n) {
    const char *lf_why = NULL; int lf_tt = 1;
    fold_row(&lf_tt, &lf_why, !!strstr(js, "\"/api/lfarm\""),
             "NOT REACHED: no arm took a fragment literal, so the page forked nothing while the worker linked");
    fold_row(&lf_tt, &lf_why, !!strstr(js, "\"/api/lkfork\""),
             "NOT REACHED: no arm received both of the worker's outcomes");
    fold_row(&lf_tt, &lf_why, param_value_is(js, "/api/lkfork", "ok", "2000"),
             "16.2.1.6.1.2: no arm linked and evaluated the whole 2000-module chain after the forks");
    fold_row(&lf_tt, &lf_why, param_value_is(js, "/api/lkfork", "bad", "SyntaxError"),
             "16.2.1.6.1.2 step 4: the chain whose deepest import names a missing binding did not reject with a "
             "SyntaxError");
    const Probe rows[] = {
        { "link-fork-arms", lf_tt, "/api/lkfork", SESS_EXPLORE, lf_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_linkfork);
