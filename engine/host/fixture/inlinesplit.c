#include "test_forced_rows.h"

/* The rows of the `inlinesplit` document (fixture/inlinesplit.h). */
static void probes_inlinesplit(const char *js, Probe *tab, int *n) {
    const char *is_why = NULL; int is_tt = 1;

    fold_row(&is_tt, &is_why, !!strstr(js, "\"/api/inlinesplit\""),
             "NOT REACHED: there is no /api/inlinesplit record at all, so the document aborted before its fetch");
    fold_row(&is_tt, &is_why, param_value_is(js, "/api/inlinesplit", "f1", "0") &&
                              param_value_is(js, "/api/inlinesplit", "l1", "36"),
             "an empty span split around two consecutive blocks does not have its fragments at 0 and 36px");
    fold_row(&is_tt, &is_why, param_value_is(js, "/api/inlinesplit", "f2", "0") &&
                              param_value_is(js, "/api/inlinesplit", "l2", "54"),
             "a span holding text around two consecutive blocks does not have its fragments at 0 and 54px");
    fold_row(&is_tt, &is_why, param_value_is(js, "/api/inlinesplit", "f3", "0") &&
                              param_value_is(js, "/api/inlinesplit", "l3", "54"),
             "two blocks separated only by collapsible white space split the span once: its fragments are not at 0 "
             "and 54px");
    fold_row(&is_tt, &is_why, param_value_is(js, "/api/inlinesplit", "f4", "18") &&
                              param_value_is(js, "/api/inlinesplit", "l4", "54"),
             "a span after a block, split around two blocks inside the `b` it holds, does not have its fragments at "
             "18 and 54px");
    fold_row(&is_tt, &is_why, param_value_is(js, "/api/inlinesplit", "h5", "18"),
             "a span holding an empty `b` after a block adds a line box to its container: its height is not 18px");
    const Probe rows[] = {
        { "inline-split-fragments", is_tt, "/api/inlinesplit", SESS_EXPLORE, is_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_inlinesplit);
