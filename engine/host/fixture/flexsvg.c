#include "test_forced_rows.h"

/* The rows of the `flexsvg` document (fixture/flexsvg.h): a replaced flex item's intrinsic inline size
   transfers its preferred height, so its container's lines are not their own input. */
static void probes_flexsvg(const char *js, Probe *tab, int *n) {
    const char *fs_why = NULL; int fs_tt = 1;
    fold_row(&fs_tt, &fs_why, !!strstr(js, "\"/api/flexsvg\""),
             "NOT REACHED: no /api/flexsvg record, so the document aborted before its fetch");
    fold_row(&fs_tt, &fs_why, param_value_is(js, "/api/flexsvg", "b1", "32") &&
                              param_value_is(js, "/api/flexsvg", "b2", "20") &&
                              param_value_is(js, "/api/flexsvg", "in", "52"),
             "css-sizing-4 §4.2: the `auto`-width column button is not its 24px-high svg's 20px, or the row item "
             "holding it and a 32px button is not 52px wide");
    fold_row(&fs_tt, &fs_why, param_value_is(js, "/api/flexsvg", "sw", "20") &&
                              param_value_is(js, "/api/flexsvg", "sh", "24"),
             "the svg in the `auto`-width column button is not laid out at its declared 20px by 24px");
    const Probe rows[] = {
        { "flex-svg-intrinsic-transfer", fs_tt, "/api/flexsvg", SESS_EXPLORE, fs_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_flexsvg);
