#include "test_forced_rows.h"

/* The rows of the `gridgap` document (fixture/gridgap.h): each box's border box and offset in the viewport,
   WxH@X_Y; Chrome for Testing 155.0.8059.84 gives every value they expect. */
static void probes_gridgap(const char *js, Probe *tab, int *n) {
    static const struct { const char *key, *want, *why; } ROWS[] = {
        { "g1", "100x10@0_0", "CSS Gaps 1 §2.3: an `inline-grid`'s width counted its percentage gap" },
        { "a2", "50x10@60_0", "CSS Gaps 1 §2.3: a percentage gap does not resolve against the laid-out width" },
        { "g2", "300x20@0_100", "CSS Gaps 1 §2.3: an `auto` height counted its percentage gap" },
        { "b2", "300x10@0_112", "CSS Gaps 1 §2.3: a percentage `row-gap` is not of the laid-out height" },
        { "g3", "300x80@0_200", "css-grid-1 §11.1: a definite grid height is not its used height" },
        { "c2", "300x10@0_218", "CSS Gaps 1 §2.3: a percentage `row-gap` does not resolve against a definite height" },
        { "g4", "300x10@0_300", "css-grid-1 §11.1: a definite grid width is not its used width" },
        { "d2", "50x10@80_300", "CSS Gaps 1 §2.3: a percentage `column-gap` is not of a definite width" },
        { "g5", "100x10@0_400", "CSS Gaps 1 §2.3: a floated grid's width counted its percentage gap" },
        { "e2", "50x10@60_400", "CSS Gaps 1 §2.3: a percentage gap does not resolve against the shrink-to-fit width" },
    };
    const char *gg_why = NULL; int gg_tt = !!strstr(js, "\"/api/gridgap\"");
    unsigned i;

    fold_row(&gg_tt, &gg_why, gg_tt,
             "NOT REACHED: there is no /api/gridgap record at all, so the document aborted before its fetch");
    for (i = 0; i < COUNTOF(ROWS); i++)
        fold_row(&gg_tt, &gg_why, param_value_is(js, "/api/gridgap", ROWS[i].key, ROWS[i].want), ROWS[i].why);
    const Probe rows[] = {
        { "grid-percentage-gap", gg_tt, "/api/gridgap", SESS_EXPLORE, gg_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_gridgap);
