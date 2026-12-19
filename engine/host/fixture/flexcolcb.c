#include "test_forced_rows.h"

/* The rows of the `flexcolcb` document (fixture/flexcolcb.h): a column flex item's block child's clientWidth, its
   border box width and left, and the item's; Chrome for Testing 155.0.8059.84 gives every value they expect. */
static void probes_flexcolcb(const char *js, Probe *tab, int *n) {
    static const struct { const char *key, *want, *why; } ROWS[] = {
        { "a", "70_70_0_140_0", "a `flex-start` item's fit-content width is not its child's percentage basis" },
        { "b", "50_50_0_100_0", "a `flex-start` item's fit-content width is not capped by the available space" },
        { "c", "70_70_80_140_80", "an `align-self: center` item is not fit-content and centred" },
        { "d", "70_70_160_140_160", "an `auto` left margin does not keep the item fit-content at the end" },
        { "e", "150_150_0_300_0", "a stretched item is not the line's cross size" },
        { "k", "40_40_0_80_0", "a multi-line `flex-start` item is not its max-content width" },
        { "l", "60_60_130_120_130", "a multi-line `flex-start` item is not on its stretched line" },
    };
    const char *cb_why = NULL; int cb_tt = !!strstr(js, "\"/api/flexcolcb\"");
    unsigned i;

    fold_row(&cb_tt, &cb_why, cb_tt,
             "NOT REACHED: there is no /api/flexcolcb record at all, so the document aborted before its fetch");
    for (i = 0; i < COUNTOF(ROWS); i++)
        fold_row(&cb_tt, &cb_why, param_value_is(js, "/api/flexcolcb", ROWS[i].key, ROWS[i].want), ROWS[i].why);
    const Probe rows[] = {
        { "flex-column-item-cb", cb_tt, "/api/flexcolcb", SESS_EXPLORE, cb_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_flexcolcb);
