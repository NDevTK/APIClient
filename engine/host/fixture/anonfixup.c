#include "test_forced_rows.h"

/* The rows of the `anonfixup` document (fixture/anonfixup.h): each box's border box in the viewport, X_Y_W_H;
   Chrome for Testing 155.0.8059.84 (paint6 profile) gives every value they expect. */
static void probes_anonfixup(const char *js, Probe *tab, int *n) {
    static const struct { const char *key, *want, *why; } ROWS[] = {
        { "cf", "0_0_1280_25",
          "Chrome: CSS 2.1 §17.2.1: an `::after` table whose content is one collapsible space does not clear the "
          "float as an empty table" },
        { "t1", "0_25_35_8",
          "Chrome: CSS 2.1 §17.2.1 stage 1 rule 3: white space between a table's cells is not removed" },
        { "a1", "0_25_20_8", "Chrome: the first of two cells around white space is misplaced" },
        { "a2", "20_25_15_8", "Chrome: the second of two cells around white space is misplaced" },
        { "t2", "0_33_35_8",
          "Chrome: CSS 2.1 §17.2.1 stage 1 rule 3: white space under `pre`, which generates a box, is not "
          "removed from a tabular container" },
        { "b1", "0_33_20_8", "Chrome: the first cell around `pre` white space is misplaced" },
        { "b2", "20_33_15_8", "Chrome: the second cell around `pre` white space is misplaced" },
        { "t3", "0_41_22_9",
          "Chrome: CSS 2.1 §17.2.1: an `::before` row whose content is one collapsible space is not an empty row" },
        { "r3", "0_41_22_9", "Chrome: the row after an empty `::before` row is misplaced" },
        { "d1", "0_41_22_9", "Chrome: the cell after an empty `::before` row is misplaced" },
        { "t4", "0_50_24_7",
          "Chrome: CSS 2.1 §17.2.1: a collapsible text sequence spliced into a row by a `display: contents` "
          "`::before` is not dropped" },
        { "r4", "0_50_24_7", "Chrome: a row holding a spliced text sequence is missized" },
        { "e1", "0_50_24_7", "Chrome: the cell beside a spliced text sequence is misplaced" },
        { "t5", "0_57_24_5",
          "Chrome: CSS 2.1 §17.2.1: an `::before` cell is not a cell of the table it is generated in" },
        { "f1", "13_57_11_5", "Chrome: the element cell after an `::before` cell is misplaced" },
        { "z", "0_62_1280_4", "Chrome: the block after the tables is misplaced" },
    };
    const char *at_why = NULL; int at_tt = !!strstr(js, "\"/api/anonfixup\"");
    unsigned i;

    fold_row(&at_tt, &at_why, at_tt,
             "NOT REACHED: there is no /api/anonfixup record at all, so the document aborted before its fetch");
    for (i = 0; i < COUNTOF(ROWS); i++)
        fold_row(&at_tt, &at_why, param_value_is(js, "/api/anonfixup", ROWS[i].key, ROWS[i].want), ROWS[i].why);
    const Probe rows[] = {
        { "anonymous-fixup", at_tt, "/api/anonfixup", SESS_EXPLORE, at_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_anonfixup);
