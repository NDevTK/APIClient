#include "test_forced_rows.h"

/* The rows of the `gridflow` document (fixture/gridflow.h): each box's border box and offset, WxH@X_Y;
   Chrome for Testing 155.0.8059.84 gives every value they expect. */
static void probes_gridflow(const char *js, Probe *tab, int *n) {
    static const struct { const char *key, *want, *why; } ROWS[] = {
        { "a1", "20x10@0_0", "css-grid-1 §8.5: column flow does not fill a column before the next" },
        { "a2", "20x10@0_10", "css-grid-1 §8.5: column flow does not fill a column before the next" },
        { "a3", "20x10@20_0", "css-grid-1 §8.5: column flow does not fill a column before the next" },
        { "a4", "20x10@20_10", "css-grid-1 §8.5: column flow does not fill a column before the next" },
        { "a5", "20x10@40_0", "css-grid-1 §8.5: column flow does not fill a column before the next" },
        { "b1", "20x10@0_0", "css-grid-1 §8.5: column flow with no rows does not keep one row" },
        { "b2", "20x10@20_0", "css-grid-1 §8.5: column flow with no rows does not keep one row" },
        { "b3", "20x10@40_0", "css-grid-1 §8.5: column flow with no rows does not keep one row" },
        { "c1", "20x20@0_0", "css-grid-1 §8.5: a column-flow row span does not move on at overflow" },
        { "c2", "20x20@20_0", "css-grid-1 §8.5: a column-flow row span does not move on at overflow" },
        { "c3", "20x10@20_20", "css-grid-1 §8.5: a column-flow row span does not move on at overflow" },
        { "d1", "40x10@0_0", "css-grid-1 §8.5: dense row packing leaves the hole a span left" },
        { "d2", "40x10@0_10", "css-grid-1 §8.5: dense row packing leaves the hole a span left" },
        { "d3", "20x10@40_0", "css-grid-1 §8.5: dense row packing leaves the hole a span left" },
        { "e1", "20x20@0_0", "css-grid-1 §8.5: dense column packing leaves the hole a span left" },
        { "e2", "20x20@20_0", "css-grid-1 §8.5: dense column packing leaves the hole a span left" },
        { "e3", "20x10@0_20", "css-grid-1 §8.5: dense column packing leaves the hole a span left" },
        { "f1", "20x10@0_0", "css-grid-1 §8.5: row-locked items add no implicit columns" },
        { "f2", "20x10@20_0", "css-grid-1 §8.5: row-locked items add no implicit columns" },
        { "f3", "20x10@40_0", "css-grid-1 §8.5: row-locked items add no implicit columns" },
        { "f4", "20x10@0_10", "css-grid-1 §8.5: row-locked items add no implicit columns" },
        { "g1", "20x10@20_0", "css-grid-1 §8.5: a sparse row-locked item is not past this step's" },
        { "g2", "40x10@40_0", "css-grid-1 §8.5: a sparse row-locked item is not past this step's" },
        { "g3", "20x10@80_0", "css-grid-1 §8.5: a sparse row-locked item is not past this step's" },
        { "h1", "20x10@20_0", "css-grid-1 §8.5: a dense row-locked item skips a free column" },
        { "h2", "40x10@40_0", "css-grid-1 §8.5: a dense row-locked item skips a free column" },
        { "h3", "20x10@0_0", "css-grid-1 §8.5: a dense row-locked item skips a free column" },
        { "i1", "20x10@0_0", "css-grid-1 §8.5: a row-only item in column flow keeps its column" },
        { "i2", "20x10@20_0", "css-grid-1 §8.5: a row-only item in column flow keeps its column" },
        { "i3", "20x10@20_10", "css-grid-1 §8.5: a row-only item in column flow keeps its column" },
        { "j1", "20x10@20_0", "css-grid-1 §8.5: a column-locked item is not placed first" },
        { "j2", "20x10@0_0", "css-grid-1 §8.5: a column-locked item is not placed first" },
        { "j3", "20x10@0_10", "css-grid-1 §8.5: a column-locked item is not placed first" },
        { "k1", "20x10@0_0", "css-grid-1 §8.5: dense column packing does not restart at line 1" },
        { "k2", "20x10@20_10", "css-grid-1 §8.5: dense column packing does not restart at line 1" },
        { "k3", "20x20@40_0", "css-grid-1 §8.5: dense column packing does not restart at line 1" },
        { "k4", "20x10@0_10", "css-grid-1 §8.5: dense column packing does not restart at line 1" },
        { "l1", "20x10@0_0", "css-grid-1 §8.5: column-locked items add no implicit rows" },
        { "l2", "20x10@0_10", "css-grid-1 §8.5: column-locked items add no implicit rows" },
        { "l3", "20x10@0_20", "css-grid-1 §8.5: column-locked items add no implicit rows" },
        { "m1", "20x10@0_10", "css-grid-1 §8.5: an earlier row keeps the column-flow cursor's column" },
        { "m2", "20x10@20_0", "css-grid-1 §8.5: an earlier row keeps the column-flow cursor's column" },
        { "m3", "20x10@20_10", "css-grid-1 §8.5: an earlier row keeps the column-flow cursor's column" },
        { "n1", "20x10@40_0", "css-grid-1 §8.5: dense packing does not restart a column item at row 1" },
        { "n2", "40x10@0_0", "css-grid-1 §8.5: dense packing does not restart a column item at row 1" },
        { "n3", "20x10@20_10", "css-grid-1 §8.5: dense packing does not restart a column item at row 1" },
        { "n4", "20x10@0_10", "css-grid-1 §8.5: dense packing does not restart a column item at row 1" },
        { "o1", "300x0@0_0", "css-grid-1 §8.5: an empty row-flow grid has a row" },
        { "o2", "300x0@0_0", "css-grid-1 §8.5: an empty column-flow grid has a row" },
        { "p1", "20x10@20_0", "css-cascade-5 §3: a placement shorthand does not override an earlier longhand" },
        { "p2", "60x10@0_10", "css-cascade-5 §3: a longhand does not override an earlier placement shorthand" },
        { "p3", "20x10@20_20", "css-cascade-5 §3: a style attribute longhand does not beat a sheet's grid-area" },
        { "p4", "20x10@40_30", "css-cascade-5 §3: a more specific grid-column does not reset grid-column-end" },
        { "pc", "a~a~a~3", "CSSOM §6.7.2: grid-area does not serialize a longhand set after it" },
        { "pd", "a~auto", "CSSOM §6.7.2: grid-row does not keep an end differing from its copied name" },
        { "pe", "a~auto", "CSSOM §6.7.2: grid-area does not omit the trailing values §8.4 restores" },
    };
    const char *gf_why = NULL; int gf_tt = !!strstr(js, "\"/api/gridflow\"");
    unsigned i;

    fold_row(&gf_tt, &gf_why, gf_tt,
             "NOT REACHED: there is no /api/gridflow record at all, so the document aborted before its fetch");
    for (i = 0; i < COUNTOF(ROWS); i++)
        fold_row(&gf_tt, &gf_why, param_value_is(js, "/api/gridflow", ROWS[i].key, ROWS[i].want), ROWS[i].why);
    const Probe rows[] = {
        { "grid-auto-flow", gf_tt, "/api/gridflow", SESS_EXPLORE, gf_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_gridflow);
