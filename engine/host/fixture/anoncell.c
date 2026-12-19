#include "test_forced_rows.h"

/* The rows of the `anoncell` document (fixture/anoncell.h): each box's border box in the viewport, X_Y_W_H;
   Chrome for Testing 155.0.8059.84 (paint6 profile) gives every value they expect. */
static void probes_anoncell(const char *js, Probe *tab, int *n) {
    static const struct { const char *key, *want, *why; } ROWS[] = {
        { "t1", "0_0_32.8125_20",
          "Chrome: CSS 2.1 §17.2.1: text directly in a table is not one anonymous cell's line of its width" },
        { "t2", "0_20_26.6875_20", "Chrome: a row's anonymous cells either side of an element cell are missized" },
        { "r2", "0_20_26.6875_20", "Chrome: a row holding anonymous cells is missized" },
        { "c2", "11.125_20_5_20", "Chrome: the element cell after an anonymous cell is misplaced" },
        { "t3", "0_40_20_60",
          "Chrome: CSS 2.2 §10.6.3: an anonymous cell's height is not its line boxes at the column's width" },
        { "t4", "0_100_16.125_20", "Chrome: text in a row group is not an anonymous row's anonymous cell" },
        { "g4", "0_100_16.125_20", "Chrome: a row group holding an anonymous row is missized" },
        { "t5", "0_120_16.125_40",
          "Chrome: CSS 2.1 §17.5.3: an anonymous cell's first line box baseline does not align its row" },
        { "r5", "0_120_16.125_40", "Chrome: the row aligning an anonymous cell's baseline is missized" },
        { "c5", "11.125_120_5_40", "Chrome: the element cell beside a baseline-aligned anonymous cell is misplaced" },
        { "t6", "0_160_17.125_68",
          "Chrome: anonymous rows either side of an element row under `border-spacing` are missized" },
        { "r6", "3_184_11.125_20", "Chrome: the element row between two anonymous rows is misplaced" },
        { "c6", "3_184_11.125_20", "Chrome: the element cell between two anonymous rows is misplaced" },
        { "k1", "0_228_100_40",
          "Chrome: CSS 2.1 §10.1: two `width: 60%` inline-blocks in an anonymous cell do not wrap at its width" },
        { "k2", "0_268_100_20",
          "Chrome: CSS 2.1 §10.1: two `width: 40%` inline-blocks in an anonymous cell do not share a line" },
        { "k3", "0_288_81.125_40",
          "Chrome: CSS 2.1 §10.1: a `width: 50%` inline-block after text in an anonymous cell does not wrap at "
          "the cell's 11.125px" },
        { "c7", "11.125_288_70_40", "Chrome: the element cell beside a wrapped anonymous cell is misplaced" },
        { "k4", "0_328_100_40",
          "Chrome: CSS 2.1 §10.1: a span's `padding-left: 90%` in an anonymous cell does not resolve against it" },
        { "t8", "0_368_29.46875_20", "Chrome: a row holding a span in an anonymous cell is missized" },
        { "s8", "13.90625_372_10.5625_11",
          "Chrome: CSSOM View §6: a span on an anonymous cell's line is not placed in that cell" },
        { "c8", "24.46875_368_5_20", "Chrome: the element cell after a span's anonymous cell is misplaced" },
        { "t9", "0_388_30_40", "Chrome: a table whose anonymous cell holds a two-line span is missized" },
        { "s9", "0_392_25.03125_31",
          "Chrome: CSSOM View §6: a span across two lines of an anonymous cell is not filled at the cell's width" },
        { "z", "0_428_1280_4", "Chrome: the block after the tables is misplaced" },
    };
    const char *at_why = NULL; int at_tt = !!strstr(js, "\"/api/anoncell\"");
    unsigned i;

    fold_row(&at_tt, &at_why, at_tt,
             "NOT REACHED: there is no /api/anoncell record at all, so the document aborted before its fetch");
    for (i = 0; i < COUNTOF(ROWS); i++)
        fold_row(&at_tt, &at_why, param_value_is(js, "/api/anoncell", ROWS[i].key, ROWS[i].want), ROWS[i].why);
    const Probe rows[] = {
        { "anonymous-cell", at_tt, "/api/anoncell", SESS_EXPLORE, at_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_anoncell);
