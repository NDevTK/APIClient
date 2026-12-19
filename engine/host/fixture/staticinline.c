#include "test_forced_rows.h"

/* The rows of the `staticinline` document (fixture/staticinline.h): css-position-3 §3.5.3's static-position
   rectangle for an absolutely positioned box whose hypothetical box is inline-level. */
static void probes_staticinline(const char *js, Probe *tab, int *n) {
    const char *si_why = NULL; int si_tt = 1;
    fold_row(&si_tt, &si_why, !!strstr(js, "\"/api/staticinline\""),
             "NOT REACHED: no /api/staticinline record, so the document aborted before its fetch");
    fold_row(&si_tt, &si_why, param_value_is(js, "/api/staticinline", "x1", "0") &&
                              param_value_is(js, "/api/staticinline", "y1", "0"),
             "css-position-3 §3.5.3: an inline-level hypothetical box on a first line is not at the inline "
             "position the line reached (x1 0) and that line's top (y1 0)");
    fold_row(&si_tt, &si_why, param_value_is(js, "/api/staticinline", "x2", "0") &&
                              param_value_is(js, "/api/staticinline", "y2", "120"),
             "css-position-3 §3.5.3: an inline-level hypothetical box on a second line is not after the box "
             "before it (x2 0) on that line's top (y2 120)");
    const Probe rows[] = {
        { "static-inline", si_tt, "/api/staticinline", SESS_EXPLORE, si_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_staticinline);
