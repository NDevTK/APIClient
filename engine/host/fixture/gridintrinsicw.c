#include "test_forced_rows.h"

/* The rows of the `gridintrinsicw` document (fixture/gridintrinsicw.h): each box's border box and offset in the
   viewport, WxH@X_Y; Chrome for Testing 155.0.8059.84 gives every value they expect. */
static void probes_gridintrinsicw(const char *js, Probe *tab, int *n) {
    static const struct { const char *key, *want, *why; } ROWS[] = {
        { "g1", "0x0@0_0", "css-grid-1 §5.2: an empty `max-content` grid is not as wide as its tracks" },
        { "g2", "145x7@1135_0", "css-grid-1 §5.2: a `max-content` grid is not its columns and gap wide" },
        { "g3", "33x5@623.5_7", "css-grid-1 §5.2: a `min-content` grid is not centred at its track width" },
        { "g4", "50x3@0_12", "css-grid-1 §5.2: a `fit-content` grid's empty auto column takes width" },
    };
    const char *gi_why = NULL; int gi_tt = !!strstr(js, "\"/api/gridintrinsicw\"");
    unsigned i;

    fold_row(&gi_tt, &gi_why, gi_tt,
             "NOT REACHED: there is no /api/gridintrinsicw record at all, so the document aborted before its fetch");
    for (i = 0; i < COUNTOF(ROWS); i++)
        fold_row(&gi_tt, &gi_why, param_value_is(js, "/api/gridintrinsicw", ROWS[i].key, ROWS[i].want), ROWS[i].why);
    const Probe rows[] = {
        { "grid-intrinsic-width", gi_tt, "/api/gridintrinsicw", SESS_EXPLORE, gi_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_gridintrinsicw);
