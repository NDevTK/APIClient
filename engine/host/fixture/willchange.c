#include "test_forced_rows.h"

/* The rows of the `willchange` document (fixture/willchange.h): css-position-3 §2.1's positioning containing
   blocks from `will-change` and `transform`. */
static void probes_willchange(const char *js, Probe *tab, int *n) {
    const char *wc_why = NULL; int wc_tt = 1;
    fold_row(&wc_tt, &wc_why, !!strstr(js, "\"/api/willchange\""),
             "NOT REACHED: no /api/willchange record, so the document aborted before its fetch");
    fold_row(&wc_tt, &wc_why, param_value_is(js, "/api/willchange", "a1", "60") &&
                              param_value_is(js, "/api/willchange", "a2", "10"),
             "css-will-change-1 §2: `will-change: transform` does not make an absolute child's containing block, "
             "or `will-change: opacity, scroll-position` does");
    fold_row(&wc_tt, &wc_why, param_value_is(js, "/api/willchange", "f3", "60") &&
                              param_value_is(js, "/api/willchange", "f4", "10") &&
                              param_value_is(js, "/api/willchange", "f5", "60"),
             "css-position-3 §2.1: `will-change: filter` or `transform: translateX(0px)` does not make a fixed "
             "child's containing block, or `will-change: position` does");
    fold_row(&wc_tt, &wc_why, param_value_is(js, "/api/willchange", "a6", "10"),
             "css-position-3 §2.1: a declared `filter: none`, the initial value, made a containing block");
    const Probe rows[] = {
        { "positioning-cb-will-change", wc_tt, "/api/willchange", SESS_EXPLORE, wc_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_willchange);
