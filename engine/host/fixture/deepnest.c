#include "test_forced_rows.h"

/* The rows of the `deepnest` document (fixture/deepnest.h). */
static void probes_deepnest(const char *js, Probe *tab, int *n) {
    const char *dn_why = NULL; int dn_tt = 1;

    fold_row(&dn_tt, &dn_why, !!strstr(js, "\"/api/deepnest\""),
             "NOT REACHED: there is no /api/deepnest record at all, so the document aborted before its fetch — a C "
             "frame per nesting level overflows the stack before the read answers");
    fold_row(&dn_tt, &dn_why, param_value_is(js, "/api/deepnest", "t", "0"),
             "CSS 2.1 §9.4.1: the innermost box under three thousand empty levels is not at the outermost's top");
    fold_row(&dn_tt, &dn_why, param_value_is(js, "/api/deepnest", "h", "10"),
             "CSS 2.1 §10.6.3: the outermost box is not the 10px of the one box with a height inside it");
    fold_row(&dn_tt, &dn_why, param_value_is(js, "/api/deepnest", "l", "0"),
             "CSS 2.1 §10.3.3: the innermost box is not at the outermost's left edge");
    const Probe rows[] = {
        { "deep-nesting-rects", dn_tt, "/api/deepnest", SESS_EXPLORE, dn_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_deepnest);
