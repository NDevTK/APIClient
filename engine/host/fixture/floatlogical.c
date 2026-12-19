#include "test_forced_rows.h"

/* The rows of the `floatlogical` document (fixture/floatlogical.h): each box's border box in the viewport, WxH@X_Y,
   and the computed `float` and `clear`; Chrome for Testing 155.0.8059.84 gives every value they expect. */
static void probes_floatlogical(const char *js, Probe *tab, int *n) {
    static const struct { const char *key, *want, *why; } ROWS[] = {
        { "a", "20x10@0_0", "an inline-start float in an ltr block is not at the left" },
        { "a2", "20x10@20_0", "a second inline-start float does not stack beside the first" },
        { "b", "20x10@180_60", "an inline-start float in an rtl block (dir attribute) is not at the right" },
        { "b2", "20x10@160_60", "a second inline-start float in an rtl block does not stack leftward" },
        { "c", "20x10@180_120", "an inline-end float in an ltr block is not at the right" },
        { "d", "20x10@0_180", "an inline-end float in an rtl block (`direction`) is not at the left" },
        { "e", "20x10@0_240",
          "a float's own `direction` decided its side; css-logical-1 §2.2 maps through its containing block's" },
        { "f", "20x10@20_300", "an inline-end float does not stack beside a physical left float in an rtl block" },
        { "g", "20x10@180_380", "`clear: inline-start` in an rtl block does not clear a right float" },
        { "h", "20x10@0_420", "`clear: inline-end` in an ltr block cleared a left float" },
        { "j", "20x10@0_500", "`clear: inline-end` in an ltr block does not clear a right float" },
        { "k", "20x10@180_540", "a float inside an inline box does not map through its block's `direction`" },
        { "cs", "inline-start_inline-start",
          "the computed `float` or `clear` does not read back as the specified flow-relative keyword" },
    };
    const char *fl_why = NULL; int fl_tt = !!strstr(js, "\"/api/floatlogical\"");
    unsigned i;

    fold_row(&fl_tt, &fl_why, fl_tt,
             "NOT REACHED: there is no /api/floatlogical record at all, so the document aborted before its fetch");
    for (i = 0; i < COUNTOF(ROWS); i++)
        fold_row(&fl_tt, &fl_why, param_value_is(js, "/api/floatlogical", ROWS[i].key, ROWS[i].want), ROWS[i].why);
    const Probe rows[] = {
        { "float-flow-relative", fl_tt, "/api/floatlogical", SESS_EXPLORE, fl_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_floatlogical);
