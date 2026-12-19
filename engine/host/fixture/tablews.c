#include "test_forced_rows.h"

/* The rows of the `tablews` document (fixture/tablews.h): each box's border box in the viewport, X_Y_W_H;
   Chrome for Testing 155.0.8059.84 (paint6 profile) gives every value they expect. */
static void probes_tablews(const char *js, Probe *tab, int *n) {
    static const struct { const char *key, *want, *why; } ROWS[] = {
        { "n1", "0_0_11.125_20", "Chrome: white space alone between two spans in a row is a box" },
        { "n2", "0_20_11.125_20", "Chrome: white space alone between two spans in a table is a box" },
        { "n3", "0_40_11.125_20", "Chrome: white space alone between two spans in a row group is a box" },
        { "n4", "0_60_13.90625_20", "Chrome: a text node ending in a space lost its space in a row" },
        { "q1", "0_80_11.125_20", "Chrome: `pre` white space alone between two spans in a row is a box" },
        { "q2", "0_100_5.5625_20", "Chrome: `pre` white space alone first in a row is a box" },
        { "q3", "0_120_5.5625_20",
          "Chrome: `pre` white space alone spliced into a row by a `display: contents` span is a box" },
        { "g1", "0_140_7.78125_20", "Chrome: a generated `pre` space beside a cell in a row is not a box" },
        { "g4", "0_160_12.78125_20", "Chrome: a generated `pre` space between two cells in a row is not a box" },
        { "w1", "0_180_300_60",
          "Chrome: a `pre` space between two cells in a block does not split their anonymous table" },
        { "z", "0_240_1280_4", "Chrome: the block after the tables is misplaced" },
    };
    const char *at_why = NULL; int at_tt = !!strstr(js, "\"/api/tablews\"");
    unsigned i;

    fold_row(&at_tt, &at_why, at_tt,
             "NOT REACHED: there is no /api/tablews record at all, so the document aborted before its fetch");
    for (i = 0; i < COUNTOF(ROWS); i++)
        fold_row(&at_tt, &at_why, param_value_is(js, "/api/tablews", ROWS[i].key, ROWS[i].want), ROWS[i].why);
    const Probe rows[] = {
        { "table-white-space", at_tt, "/api/tablews", SESS_EXPLORE, at_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_tablews);
