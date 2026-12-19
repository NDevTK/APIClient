#include "test_forced_rows.h"

/* The rows of the `flexcolwrap` document (fixture/flexcolwrap.h): a multi-line column item's block child's
   clientWidth, its border box width and left, and the item's; Chrome for Testing 155.0.8059.84 gives every value
   they expect. */
static void probes_flexcolwrap(const char *js, Probe *tab, int *n) {
    static const struct { const char *key, *want, *why; } ROWS[] = {
        { "f", "65_65_0_130_0", "a multi-line stretched item is not its line's stretched cross size" },
        { "g", "85_85_130_170_130", "the second line is not after the first's stretched cross size" },
    };
    const char *cw_why = NULL; int cw_tt = !!strstr(js, "\"/api/flexcolwrap\"");
    unsigned i;

    fold_row(&cw_tt, &cw_why, cw_tt,
             "NOT REACHED: there is no /api/flexcolwrap record, so the document aborted before its fetch; a "
             "multi-line stretched item measured outside its container's flex lines context re-entered the lines "
             "(css-flexbox-1 §9.2 step 3, item E)");
    for (i = 0; i < COUNTOF(ROWS); i++)
        fold_row(&cw_tt, &cw_why, param_value_is(js, "/api/flexcolwrap", ROWS[i].key, ROWS[i].want), ROWS[i].why);
    const Probe rows[] = {
        { "flex-column-wrap-item-cb", cw_tt, "/api/flexcolwrap", SESS_EXPLORE, cw_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_flexcolwrap);
