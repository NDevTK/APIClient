#include "test_forced_rows.h"

/* The rows of the `scrollarea` document (fixture/scrollarea.h); Chrome 155.0.8059.84 and Firefox 158.0.1 give
   every value they expect. The rest is read from the counter element_view.c raises where EV_VIEW_STEP yields
   inside the walk. */
static void probes_scrollarea(const char *js, Probe *tab, int *n) {
    static const struct { const char *key, *want, *why; } ROWS[] = {
        { "sh", "210", "CSSOM VIEW §2: the deep subtree's scrolling area is not 200 paddings over a 10px leaf" },
        { "sw", "500", "css-overflow-3 §3.3: the over-constrained leaf's border box does not reach 500" },
        { "m3", "130", "css-overflow-3 §3.3: a block's trailing margin area is not in its container's area" },
        { "m4", "250", "css-overflow-3 §3.3: an inline-block's right margin area is not in its container's area" },
        { "m5", "250", "css-overflow-3 §3.3: a flex item's margin area is not in its container's area" },
        { "m6", "200", "css-overflow-3 §3.3: a grid item's margin area does not end at its 200px track" },
        { "r1", "80", "CSS 2.2 §3.1: an svg's own children were folded into its container's scrolling area" },
        { "r2", "50", "CSS 2.2 §3.1: a canvas's fallback content was folded into its container's scrolling area" },
        { "ch", "50", "CSSOM VIEW §6: the clipped box's clientHeight is not its 50px padding edge" },
        { "lh", "600", "CSSOM VIEW §2: the wide subtree's scrolling area is not 300 blocks of 2px" },
        { "lw", "100", "CSSOM VIEW §2: the wide subtree's scrolling area is wider than its box" },
        { "rh", "2300", "CSSOM VIEW §6 step 4: the root's scrollHeight is not the viewport's scrolling area" },
        { "rt", "100", "CSSOM VIEW §6's scrollTop setter step 8: the root did not scroll the viewport to 100" },
        { "nt", "0", "CSSOM VIEW §6's scrollTop setter step 10: a box with no scrolling box was scrolled" },
        { "w1", "200", "CSSOM VIEW §4's scrollTo(0, 200) did not scroll the viewport to 200" },
        { "w2", "250", "CSSOM VIEW §4's scrollBy({top: 50}) did not add 50 to the viewport's position" },
        { "w3", "300", "CSSOM VIEW §6's scrollTo step 8: the root did not scroll the viewport to 300" },
        { "f1", "0", "HTML §6.6.6 focus() step 4: focus({preventScroll: true}) scrolled the viewport" },
        { "f2", "moved", "HTML §6.6.6 focus() step 4: focus() did not scroll a below-the-fold element into view" },
        { "ot", "2300", "CSSOM VIEW §7: the offsetTop of a block after 2300px of blocks is not 2300" },
        { "oh", "0", "CSSOM VIEW §7: an empty block's offsetHeight is not 0" },
        { "lt", "648", "CSSOM VIEW §7: the last of #sa2's 300 2px blocks is not at offsetTop 648" },
        { "gw", "100px", "CSSOM §9: getComputedStyle's width of an auto-width block is not its used 100px" },
        { "gt", "100px", "CSSOM §9: getComputedStyle's top of an absolutely positioned `top: auto` box is not its "
                         "static position, 100px" },
    };
    const char *rests = strstr(js, "\"_layoutScrollAreaRests\":");
    long nrests = rests ? strtol(rests + strlen("\"_layoutScrollAreaRests\":"), NULL, 10) : -1;
    const char *sa_why = NULL; int sa_tt = !!strstr(js, "\"/api/scrollarea\"");
    const char *sar_why = NULL; int sar_tt = 1;
    unsigned i;

    fold_row(&sa_tt, &sa_why, sa_tt,
             "NOT REACHED: there is no /api/scrollarea record at all, so the document aborted before its fetch");
    for (i = 0; i < COUNTOF(ROWS); i++)
        fold_row(&sa_tt, &sa_why, param_value_is(js, "/api/scrollarea", ROWS[i].key, ROWS[i].want), ROWS[i].why);
    fold_row(&sar_tt, &sar_why, rests != NULL,
             "the result document carries no `_layoutScrollAreaRests` row from solver/metrics/layout.def");
    fold_row(&sar_tt, &sar_why, nrests >= 1,
             "CSSOM VIEW §6's `scrollHeight` over a walk wider than one activation took no rest, so the scrolling "
             "area ran to completion instead of yielding inside the walk");
    const Probe rows[] = {
        { "scroll-area-extent", sa_tt, "/api/scrollarea", SESS_EXPLORE, sa_why },
        { "scroll-area-rests", sar_tt, "/api/scrollarea", SESS_EXPLORE, sar_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_scrollarea);
