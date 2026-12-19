#include "test_forced_rows.h"

/* The rows of the `anontable` document (fixture/anontable.h): each box's border box in the viewport, X_Y_W_H;
   Chrome for Testing 155.0.8059.84 gives every value they expect. */
static void probes_anontable(const char *js, Probe *tab, int *n) {
    static const struct { const char *key, *want, *why; } ROWS[] = {
        { "a", "0_0_300_38",
          "Chrome: CSS 2.1 §17.4: the block does not hold the anonymous table wrapper, its cells and its two blocks" },
        { "p", "0_0_300_7",
          "Chrome: the block before the anonymous table is misplaced" },
        { "c1", "3_10_30_20",
          "Chrome: CSS 2.1 §17.2.1: two cells in a block are not one anonymous table under the block's inherited border-spacing" },
        { "c2", "36_10_40_20",
          "Chrome: CSS 2.1 §17.2.1 stage 1 rule 4: the comment and white space between two cells split the anonymous table" },
        { "q", "0_33_300_5",
          "Chrome: the block after the anonymous table is not placed below its wrapper" },
        { "e", "0_38_200_20",
          "Chrome: two table-row boxes in a block do not make one anonymous table" },
        { "r1", "0_38_60_9",
          "Chrome: an anonymous table row is misplaced or missized" },
        { "c4", "0_38_60_9",
          "Chrome: an anonymous table's cell does not take its declared width" },
        { "r2", "0_47_60_11",
          "Chrome: the second row of an anonymous table is misplaced" },
        { "c5", "0_47_60_11",
          "Chrome: a cell does not take its anonymous table's column width" },
        { "fi", "0_58_150_14",
          "Chrome: a flex item holding table rows is missized" },
        { "r3", "0_58_50_8",
          "Chrome: an anonymous table in a flex item is not sized to its column" },
        { "c6", "0_58_50_8",
          "Chrome: an anonymous table's cell in a flex item is misplaced" },
        { "r4", "0_66_50_6",
          "Chrome: the second row in a flex item is misplaced" },
        { "c7", "0_66_50_6",
          "Chrome: the second cell in a flex item is misplaced" },
        { "z", "0_72_1280_4",
          "Chrome: the block after the flex container is misplaced" },
    };
    const char *at_why = NULL; int at_tt = !!strstr(js, "\"/api/anontable\"");
    unsigned i;

    fold_row(&at_tt, &at_why, at_tt,
             "NOT REACHED: there is no /api/anontable record at all, so the document aborted before its fetch");
    for (i = 0; i < COUNTOF(ROWS); i++)
        fold_row(&at_tt, &at_why, param_value_is(js, "/api/anontable", ROWS[i].key, ROWS[i].want), ROWS[i].why);
    const Probe rows[] = {
        { "anonymous-table", at_tt, "/api/anontable", SESS_EXPLORE, at_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_anontable);
