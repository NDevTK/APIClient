#include "test_forced_rows.h"

/* The rows of the `gridminimum` document (fixture/gridminimum.h): each box's border box and offset in the
   viewport, WxH@X_Y; Chrome for Testing 155.0.8059.84 gives every value they expect. */
static void probes_gridminimum(const char *js, Probe *tab, int *n) {
    static const struct { const char *key, *want, *why; } ROWS[] = {
        { "a", "120x10@0_0", "css-grid-1 §11.5: a `max-content` item contributes less than its min-content size" },
        { "a2", "180x10@120_0", "css-grid-1 §11.5: a `max-content` item's track is not its minimum contribution" },
        { "b", "60x10@0_50", "css-grid-1 §11.5: a `min-content` item contributes other than its min-content size" },
        { "b2", "240x10@60_50", "css-grid-1 §11.5: a `min-content` item's track is not its minimum contribution" },
        { "c", "60x10@0_100", "css-sizing-3 §3.2: a `fit-content` item is not its min-content size in a narrow area" },
        { "c2", "250x10@50_100", "css-grid-1 §11.5: a `fit-content` item does not contribute its used minimum" },
        { "d", "50x10@0_150", "css-grid-1 §6.6: an `auto` item is not stretched to its area" },
        { "d2", "250x10@50_150", "css-grid-1 §6.6: a content size suggestion exceeds the fixed max of its tracks" },
        { "e", "60x10@0_200", "css-sizing-3 §3.2: a `fit-content` item is not its min-content size in a narrow area" },
        { "e2", "250x10@50_200", "css-grid-1 §11.5: a `min-width: 0` item does not contribute zero" },
        { "f", "120x10@0_250", "css-grid-1 §11.5: a scroll container's `max-content` width is not its contribution" },
        { "f2", "180x10@120_250", "css-grid-1 §11.5: a scroll container's preferred size does not set its track" },
    };
    const char *gm_why = NULL; int gm_tt = !!strstr(js, "\"/api/gridminimum\"");
    unsigned i;

    fold_row(&gm_tt, &gm_why, gm_tt,
             "NOT REACHED: there is no /api/gridminimum record at all, so the document aborted before its fetch");
    for (i = 0; i < COUNTOF(ROWS); i++)
        fold_row(&gm_tt, &gm_why, param_value_is(js, "/api/gridminimum", ROWS[i].key, ROWS[i].want), ROWS[i].why);
    const Probe rows[] = {
        { "grid-minimum-contribution", gm_tt, "/api/gridminimum", SESS_EXPLORE, gm_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_gridminimum);
