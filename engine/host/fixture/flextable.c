#include "test_forced_rows.h"

/* The rows of the `flextable` document (fixture/flextable.h): each box's border box and offset, WxH@X_Y;
   Chrome for Testing 155.0.8059.84 gives every value they expect. */
static void probes_flextable(const char *js, Probe *tab, int *n) {
    static const struct { const char *key, *want, *why; } ROWS[] = {
        { "c1", "300x80", "CSS 2.1 §17.4: a centred table item does not size its flex line" },
        { "a1", "22x32@10_24", "CSS 2.1 §17.4: a table item is not centred at its wrapper's height" },
        { "c2", "300x46", "CSS 2.1 §17.4: a table item's border and padding do not size the flex line once" },
        { "a2", "36x46@0_0", "CSS 2.1 §17.4: a table item's border and padding are not counted once" },
        { "c3", "300x48", "CSS 2.1 §17.4: a top caption does not add to a table item's line" },
        { "a3", "26x48@0_0", "CSS 2.1 §17.4: a table item's wrapper does not hold its caption" },
        { "b3", "26x12@0_0", "CSS 2.1 §17.4.1: a top caption is not above the table box" },
        { "c4", "300x73", "CSS 2.1 §17.5.3: a column flex container does not sum its table item's rows" },
        { "a4", "300x68@0_0", "CSS 2.1 §17.5.3: a table item in a column does not have its rows' height" },
        { "b4", "300x5@0_68", "CSS 2.1 §17.5.3: the item after a table in a column is not placed below it" },
        { "c5", "1280x43", "CSS 2.1 §17.4: a table grid item does not size its row" },
        { "a5", "100x38@0_0", "CSS 2.1 §17.4: a table grid item does not have its wrapper's height" },
        { "b5", "100x5@0_38", "CSS 2.1 §17.4: the grid item after a table is not in the next row" },
        { "c6", "300x80", "CSS 2.1 §17.4.1: a bottom caption grows an 80px flex line" },
        { "a6", "24x41@10_39", "CSS 2.1 §17.4.1: an end-aligned table item does not end at its bottom caption" },
        { "b6", "24x7@10_73", "CSS 2.1 §17.4.1: a bottom caption is not below the table box" },
        { "c7", "300x80", "css-flexbox-1 §9.4: a stretched table item's sibling does not size the line" },
        { "a7", "24x80@10_0", "css-flexbox-1 §4: a stretched table item's wrapper does not fill its line" },
        { "b7", "24x6@10_0", "css-flexbox-1 §4: a stretched table item's caption is not at its wrapper's top" },
        { "c8", "300x16", "css-tables-3 §3.9.1: a growing table item's line is not its padded rows" },
        { "a8", "300x16@0_0", "css-tables-3 §3.9.1: a growing table item is not given its flexed width" },
        { "c9", "300x26", "css-flexbox-1 §4: a caption-wide table item's margins do not size the line" },
        { "a9", "90x16@7_5", "css-flexbox-1 §4: a wide caption does not widen its table item" },
        { "b9", "90x4@7_5", "css-flexbox-1 §4: a wide caption is not at its table item's top" },
        { "c10", "50x12", "css-tables-3 §3.9.1: a table wider than its container changes the line" },
        { "a10", "82x12@0_0", "css-tables-3 §3.9.1: a table item is narrower than its min-content width" },
        { "b10", "0x5@82_0", "css-flexbox-1 §9.7: the item after a min-content table does not shrink to zero" },
        { "c11", "1280x60", "css-grid-1 §6.2: a stretched table grid item changes its row" },
        { "a11", "100x60@0_0", "css-grid-1 §6.2: a table grid item is not stretched to its area" },
        { "b11", "100x8@0_0", "css-grid-1 §6.2: a stretched table grid item's caption is not at its top" },
        { "c12", "200x100", "css-flexbox-1 §9.7: a column container's declared height is not kept" },
        { "a12", "200x100@0_0", "css-flexbox-1 §9.7: a growing table item in a column is not its flexed height" },
        { "c14", "50x12", "css-tables-3 §3.9.1: a `min-width: 0` table item changes its line" },
        { "a14", "82x12@0_0", "css-tables-3 §3.9.1: a `min-width: 0` table item shrinks below its min-content width" },
        { "b14", "0x5@82_3.5", "css-tables-3 §3.9.1: a `min-width: 0` table item's sibling takes its share" },
        { "c16", "300x40", "css-flexbox-1 §8.1: an auto-margined table item's sibling does not size the line" },
        { "a16", "34x14@261_26", "css-flexbox-1 §8.1: a table item's auto margins do not push it to the end" },
        { "b16", "5x40@295_0", "css-flexbox-1 §8.1: the item after an auto-margined table is misplaced" },
    };
    const char *fl_why = NULL; int fl_tt = !!strstr(js, "\"/api/flextable\"");
    unsigned i;

    fold_row(&fl_tt, &fl_why, fl_tt,
             "NOT REACHED: there is no /api/flextable record at all, so the document aborted before its fetch");
    for (i = 0; i < COUNTOF(ROWS); i++)
        fold_row(&fl_tt, &fl_why, param_value_is(js, "/api/flextable", ROWS[i].key, ROWS[i].want), ROWS[i].why);
    const Probe rows[] = {
        { "table-item", fl_tt, "/api/flextable", SESS_EXPLORE, fl_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_flextable);
