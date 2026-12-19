#include "test_forced_rows.h"

/* The rows of the `floatshift` document (fixture/floatshift.h): each box's border box in the viewport, WxH@X_Y;
   Chrome for Testing 155.0.8059.84 gives every value they expect. */
static void probes_floatshift(const char *js, Probe *tab, int *n) {
    static const struct { const char *key, *want, *why; } ROWS[] = {
        { "a", "40x10@0_30", "Chrome: a line too narrow beside a float is not shifted below it" },
        { "b", "50x10@0_90", "Chrome: a shifted line is not shifted again past a second, narrower float" },
        { "c1", "40x10@0_130", "Chrome: a line with two pieces is not shifted for its first" },
        { "c2", "40x10@42.5_130", "Chrome: a shifted line's content is not chosen again at its wider width" },
        { "e1", "40x10@0_170", "Chrome: a line a forced break closes is not shifted below the float" },
        { "e2", "10x10@0_180", "Chrome: the line after a shifted one does not start below it" },
        { "d", "24x17@0_208", "Chrome: text beside a percentage float in a flex item is not shifted below it" },
        { "D", "1280x36@0_190", "Chrome: a flex container's height does not hold a shifted line" },
    };
    const char *fs_why = NULL; int fs_tt = !!strstr(js, "\"/api/floatshift\"");
    unsigned i;

    fold_row(&fs_tt, &fs_why, fs_tt,
             "NOT REACHED: there is no /api/floatshift record at all, so the document aborted before its fetch");
    for (i = 0; i < COUNTOF(ROWS); i++)
        fold_row(&fs_tt, &fs_why, param_value_is(js, "/api/floatshift", ROWS[i].key, ROWS[i].want), ROWS[i].why);
    const Probe rows[] = {
        { "float-shift", fs_tt, "/api/floatshift", SESS_EXPLORE, fs_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_floatshift);
