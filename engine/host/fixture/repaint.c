#include "test_forced_rows.h"

/* The rows of the `repaint` document (fixture/repaint.h): the colours before the writes, then after a focus, a control's
   value, a canvas's drawing, a scroll, a shadow root and an option's selectedness. */
static void probes_repaint(const char *js, Probe *tab, int *n) {
    const char *why = NULL;
    int tt = 1;

    fold_row(&tt, &why, param_value_is(js, "/api/repaint", "a", "ffffff_ffffff_ffffff_ffffff_ffffff_ffffff"),
             "the child documents were not painted before the writes");
    fold_row(&tt, &why, param_value_is(js, "/api/repaint", "b", "010203_040506_0d0e0f_070809_0a0b0c_cecece"),
             "a write that changed what a document shows painted no frame by itself");
    const Probe rows[] = { { "repaint", tt, "/api/repaint", SESS_EXPLORE, why } };
    probes_append(tab, n, rows, 1);
}

TF_ROWS(probes_repaint);
