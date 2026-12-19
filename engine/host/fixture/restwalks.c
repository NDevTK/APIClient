#include "test_forced_rows.h"

/* The rows of the `restwalks` document (fixture/restwalks.h): each box's border box in the viewport, WxH@X_Y;
   Chrome for Testing 155.0.8059.84 gives every value they expect. */
static void probes_restwalks(const char *js, Probe *tab, int *n) {
    static const struct { const char *key, *want, *why; } ROWS[] = {
        { "R", "1280x13@0_0", "Chrome: a row flex container is not as tall as its tallest item" },
        { "r1", "10x10@0_0", "Chrome: an empty flex item is not sized by its ::before and ::after boxes" },
        { "r2", "10x13@10_0", "Chrome: a flex item is not sized by its generated boxes and its child" },
        { "C", "10x30@0_13", "Chrome: a column flex item's height is not its items' and its generated boxes'" },
        { "c1", "10x10@0_18", "Chrome: a column flex container's first item does not follow its ::before box" },
        { "F", "20x13@0_43", "Chrome: a flex item's width is not its float's, nor its height its in-flow boxes'" },
        { "f1", "20x3@0_53", "Chrome: a block beside a float does not follow its in-flow siblings" },
        { "W", "10x20@0_56", "Chrome: a grid flex item is not sized by its generated items" },
        { "w1", "4x4@10_57", "Chrome: a baseline-aligned item does not take the grid's first baseline" },
        { "S", "8x6@4_76", "Chrome: a replaced flex item's transform is not taken against its used main size" },
        { "N", "6x3@0_82", "Chrome: a nested flex item's white-space text sequence is not unrendered" },
        { "n1", "6x3@0_82", "Chrome: a nested flex container's item does not follow an unrendered sequence" },
        { "A", "20x4@0_85", "Chrome: a box whose scrollWidth was read by the script filling it is not at its place" },
        { "sw", "30", "Chrome: a scrollWidth over a just-inserted subtree does not fold its generated boxes" },
        { "sr", "8x6@4_76", "Chrome: a just-inserted replaced flex item's rect is not its used main size moved" },
        { "gr", "0x0@0_89", "Chrome: a parse-time rect of a size-contained grid float is not as if empty" },
        { "P", "1280x20@0_89", "Chrome: a broken inline box's block-level ::before and ::after are not stacked" },
        { "Q", "4x2@0_109", "Chrome: an absolutely positioned box is not at its static position" },
        { "qt", "20", "Chrome: an offsetTop over a just-inserted container is not the static position" },
        { "qh", "2", "Chrome: an absolutely positioned grid's item does not stretch over its row" },
    };
    const char *rw_why = NULL; int rw_tt = !!strstr(js, "\"/api/restwalks\"");
    unsigned i;

    fold_row(&rw_tt, &rw_why, rw_tt,
             "NOT REACHED: there is no /api/restwalks record at all, so the document aborted before its fetch");
    for (i = 0; i < COUNTOF(ROWS); i++)
        fold_row(&rw_tt, &rw_why, param_value_is(js, "/api/restwalks", ROWS[i].key, ROWS[i].want), ROWS[i].why);
    const Probe rows[] = {
        { "rest-walks", rw_tt, "/api/restwalks", SESS_EXPLORE, rw_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_restwalks);
