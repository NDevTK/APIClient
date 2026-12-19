#include "test_forced_rows.h"

/* The rows of the `absstatic` document (fixture/absstatic.h): each box's border box and offset, WxH@X_Y;
   Chrome for Testing 155.0.8059.84 gives every value they expect. */
static void probes_absstatic(const char *js, Probe *tab, int *n) {
    static const struct { const char *key, *want, *why; } ROWS[] = {
        { "n", "100x50@0_0", "css-position-3 §3.5.3: a flex child with no block container ancestor is not at its column's start" },
        { "s1", "50x20@125_0", "css-flexbox-1 §4.1: `justify-content: center` does not centre the main-axis static position" },
        { "s2", "50x20@0_40", "css-flexbox-1 §4.1: `align-items: center` does not centre the cross-axis static position" },
        { "s3", "50x20@125_0", "css-flexbox-1 §4.1: a column's cross axis is not aligned by `align-self` (justify-self ignored)" },
        { "s4", "50x20@250_0", "css-flexbox-1 §4.1: `flex-end` does not put the margin box at the main-end content edge" },
        { "s5", "50x20@250_0", "css-flexbox-1 §4.1: `space-between` in `row-reverse` does not fall back to the right edge" },
        { "s6", "30x10@135_45", "css-position-3 §3.5.1: an auto-sized box is not fitted and centred on both axes" },
        { "s7", "50x20@125_0", "css-flexbox-1 §4.1: `space-around` does not fall back to `center`" },
        { "s8", "50x20@130_0", "css-position-3 §3.5.3: the margin box, auto margins as zero, is not what is centred" },
        { "s9", "50x20@12_10", "css-flexbox-1 §4.1: the rectangle is not the content box inside border and padding" },
        { "s10", "50x0@0_0", "css-position-3 §3.5.1: `stretch` does not take its start fallback with a fit-content height" },
        { "s11", "50x20@0_0", "css-align-3 §4.2: `baseline` does not fall back to self-start" },
        { "s12", "50x20@0_80", "css-align-3 §4.2: `last baseline` does not fall back to self-end" },
        { "s13", "50x20@250_40", "css-flexbox-1 §4.1: an `rtl` row does not start at the right edge, centred across" },
        { "s14", "30x10@135_90", "css-position-3 §3.5.1: auto margins are not zero for a centred, end-aligned fit-content box" },
        { "s15", "50x20@0_0", "css-flexbox-1 §4.1: `end` in an `rtl` column is not the left content edge" },
        { "s16", "50x20@0_80", "css-flexbox-1 §4.1: `column-reverse` does not start at the bottom content edge" },
        { "s17", "400x5@-50_0", "css-position-3 §3.5.1: `safe` was not ignored for an overflowing centred box" },
        { "s18", "50x20@125_40", "css-position-3 §3.5.3: a centred position is not measured from a padded positioned ancestor" },
        { "s19", "50x20@250_0", "css-align-3 §4.2: `baseline` in an `rtl` column did not take Chrome's flex-start, not self-start" },
        { "s20", "50x20@0_0", "css-align-3 §4.2: `last baseline` in an `rtl` column did not take Chrome's flex-end" },
        { "t1", "50x20@125_40", "css-grid-1 §9.2: `justify-items`/`align-items: center` do not centre the static position" },
        { "t2", "50x20@250_40", "css-grid-1 §9.2: `justify-self: end` with `align-self: center` is not right and centred" },
        { "t3", "50x20@0_0", "css-grid-1 §9.2: the area was not the content edges whatever `justify-content` moves" },
        { "t4", "50x20@135_0", "css-position-3 §3.5.3: a grid that is the containing block does not give its padding edges" },
        { "t5", "50x20@20_10", "css-grid-1 §9.2: the area's edges are not the content edges inside the padding" },
        { "t6", "30x10@135_0", "css-position-3 §3.5.1: an auto-sized grid child is not fitted and centred" },
        { "t7", "50x20@0_0", "css-position-3 §3.5.1: `stretch` does not take its start fallback in a grid" },
        { "t8", "50x20@125_0", "css-position-3 §3.5.3: a grid that is not the containing block did not ignore `grid-column`" },
        { "t9", "50x20@250_0", "css-grid-1 §9.2: an `rtl` grid's start is not its right content edge" },
        { "t10", "50x20@250_0", "css-align-3 §4.2: `justify-self: baseline` in an `rtl` grid did not take Chrome's start" },
        { "t11", "50x20@0_0", "css-align-3 §4.2: `justify-self: last baseline` in an `rtl` grid did not take Chrome's end" },
    };
    const char *as_why = NULL; int as_tt = !!strstr(js, "\"/api/absstatic\"");
    unsigned i;

    fold_row(&as_tt, &as_why, as_tt,
             "NOT REACHED: there is no /api/absstatic record at all, so the document aborted before its fetch");
    for (i = 0; i < COUNTOF(ROWS); i++)
        fold_row(&as_tt, &as_why, param_value_is(js, "/api/absstatic", ROWS[i].key, ROWS[i].want), ROWS[i].why);
    const Probe rows[] = {
        { "abs-flex-grid-static-position", as_tt, "/api/absstatic", SESS_EXPLORE, as_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_absstatic);
