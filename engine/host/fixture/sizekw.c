#include "test_forced_rows.h"

/* The rows of the `sizekw` document (fixture/sizekw.h): css-sizing-3 §3.2's intrinsic size keywords as a
   `width`, in a contribution and as a used width. */
static void probes_sizekw(const char *js, Probe *tab, int *n) {
    const char *kw_why = NULL; int kw_tt = 1;
    fold_row(&kw_tt, &kw_why, !!strstr(js, "\"/api/sizekw\""),
             "NOT REACHED: no /api/sizekw record, so the document aborted before its fetch");
    fold_row(&kw_tt, &kw_why, param_value_is(js, "/api/sizekw", "a", "70") &&
                              param_value_is(js, "/api/sizekw", "b", "40") &&
                              param_value_is(js, "/api/sizekw", "c", "70") &&
                              param_value_is(js, "/api/sizekw", "o", "70"),
             "css-sizing-3 §3.2: the column's `max-content`, `min-content` and `fit-content` items are not 70, 40 "
             "and 70px, or the `inline-flex` column is not their 70px max-content contribution");
    fold_row(&kw_tt, &kw_why, param_value_is(js, "/api/sizekw", "d", "50") &&
                              param_value_is(js, "/api/sizekw", "e", "70"),
             "css-sizing-3 §3.2: in 50px, `fit-content` is not min(70, max(40, 50)) = 50px or `max-content` is "
             "not 70px");
    const Probe rows[] = {
        { "sizing-keyword-width", kw_tt, "/api/sizekw", SESS_EXPLORE, kw_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_sizekw);
