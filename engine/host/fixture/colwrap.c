#include "test_forced_rows.h"

/* The rows of the `colwrap` document (fixture/colwrap.h): each multi-line column flex container's border box in
   the viewport, WxH@X_Y; Chrome for Testing 155.0.8059.84 gives every value they expect. */
static void probes_colwrap(const char *js, Probe *tab, int *n) {
    static const struct { const char *key, *want, *why; } ROWS[] = {
        { "a", "60x100@0_0", "css-flexbox-1 §9.9.2: two lines of a definite-height column are not summed" },
        { "b", "60x80@0_200", "a `max-height` column's lines are not summed, or its height is not its longest line" },
        { "c", "87x100@0_400", "the cross gap or a wider item's line is not in the sum" },
        { "d", "110x100@0_600", "three lines of five items are not summed" },
        { "e", "60x100@0_800", "`column-reverse` lines are not summed" },
        { "g", "72x102@0_1000", "padding and border are not around the summed lines" },
        { "h", "60x100@0_1200", "an item taller than the container does not take its own line" },
        { "i", "60x30@0_1400", "items taller than the container do not each take a line" },
        { "j", "60x100@0_1600", "a floated block-level column container is not as wide as its lines" },
        { "l", "30x120@0_1800", "a `min-height` above the height does not hold every item on one line" },
        { "m", "60x100@0_2000", "shrinkable items are not collected by their hypothetical main sizes" },
        { "n", "60x100@0_2200", "a border-box height's top padding is not out of the inner main size" },
    };
    const char *cw_why = NULL; int cw_tt = !!strstr(js, "\"/api/colwrap\"");
    unsigned i;

    fold_row(&cw_tt, &cw_why, cw_tt,
             "NOT REACHED: there is no /api/colwrap record at all, so the document aborted before its fetch");
    for (i = 0; i < COUNTOF(ROWS); i++)
        fold_row(&cw_tt, &cw_why, param_value_is(js, "/api/colwrap", ROWS[i].key, ROWS[i].want), ROWS[i].why);
    static const struct { const char *key, *want, *why; } HEIGHTS[] = {
        { "c2", "60x90", "a `min-height` does not floor the longest line" },
        { "d2", "60x90", "unequal items' longest line is not the height" },
        { "e2", "60x85", "the row gap is not in the longest line" },
        { "g2", "60x100", "a line longer than `max-height` is not clamped to it" },
        { "h2", "60x100", "a border-box padding is not out of the content-box `max-height`" },
        { "i2", "200x80", "a block-level column wrap container is not its longest line tall" },
        { "k2", "60x95", "the longer of two lines is not the height" },
        { "n2", "30x100", "a `nowrap` column is not its sum clamped" },
        { "o2", "60x90", "an item's margin is not in its line" },
        { "p2", "30x120", "a percentage `max-height` does not resolve against a definite parent" },
        { "q2", "100x21", "a column with room for every item is not as wide as its widest" },
    };
    const char *ch_why = NULL; int ch_tt = !!strstr(js, "\"/api/colwrap\"");

    fold_row(&ch_tt, &ch_why, ch_tt,
             "NOT REACHED: there is no /api/colwrap record at all, so the document aborted before its fetch");
    for (i = 0; i < COUNTOF(HEIGHTS); i++)
        fold_row(&ch_tt, &ch_why, param_value_is(js, "/api/colwrap", HEIGHTS[i].key, HEIGHTS[i].want),
                 HEIGHTS[i].why);
    const Probe rows[] = {
        { "column-wrap-intrinsic-width", cw_tt, "/api/colwrap", SESS_EXPLORE, cw_why },
        { "column-wrap-auto-height", ch_tt, "/api/colwrap", SESS_EXPLORE, ch_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_colwrap);
