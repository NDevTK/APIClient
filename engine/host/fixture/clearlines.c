#include "test_forced_rows.h"

/* The rows of the `clearlines` document (fixture/clearlines.h): a block's border box and offset, WxH@X_Y, or a
   span's left edge; Chrome for Testing 155.0.8059.84 gives every value they expect. */
static void probes_clearlines(const char *js, Probe *tab, int *n) {
    static const struct { const char *key, *want, *why; } ROWS[] = {
        { "q1", "200x10@0_30", "CSS 2.2 §9.5.2: a cleared paragraph is not below the float it clears" },
        { "s1", "0", "CSS 2.2 §9.5: a cleared paragraph's line is shortened by a float above it" },
        { "q2", "200x10@0_130", "CSS 2.2 §9.5.2: clearance does not absorb the cleared box's top margin" },
        { "s2", "0", "CSS 2.2 §9.5: a cleared paragraph's line is shortened by a float above it" },
        { "q3", "200x10@0_224", "CSS 2.2 §9.5.2: a first child is not cleared below its escaping parent's float" },
        { "s3", "0", "CSS 2.2 §9.5: a cleared first child's line is shortened by a float above it" },
        { "q4", "200x10@0_314", "CSS 2.2 §9.5.2: a box whose margin escapes into its child is not cleared" },
        { "r4", "200x10@0_314", "CSS 2.2 §8.3.1: the child's margin does not collapse into the cleared box's" },
        { "s4", "0", "CSS 2.2 §9.5: a cleared box's child's line is shortened by a float above it" },
    };
    const char *cl_why = NULL; int cl_tt = !!strstr(js, "\"/api/clearlines\"");
    unsigned i;

    fold_row(&cl_tt, &cl_why, cl_tt,
             "NOT REACHED: there is no /api/clearlines record at all, so the document aborted before its fetch");
    for (i = 0; i < COUNTOF(ROWS); i++)
        fold_row(&cl_tt, &cl_why, param_value_is(js, "/api/clearlines", ROWS[i].key, ROWS[i].want), ROWS[i].why);
    const Probe rows[] = {
        { "clearance-line-boxes", cl_tt, "/api/clearlines", SESS_EXPLORE, cl_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_clearlines);
