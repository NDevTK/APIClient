#include "test_forced_rows.h"

/* The rows of the `gridalign` document (fixture/gridalign.h): each item's offset from its container's content
   box, x_y; Chrome 155.0.8059.84 and Firefox 158.0.1 give every value they expect. */
static void probes_gridalign(const char *js, Probe *tab, int *n) {
    static const struct { const char *key, *want, *why; } ROWS[] = {
        { "a1", "0_0", "css-align-3 §4.1: `start` is not flush with the area's start edges" },
        { "a2", "80_70", "css-align-3 §4.1: `end` is not flush with the area's end edges" },
        { "a3", "40_35", "css-align-3 §4.1: `center` does not centre the item in its area" },
        { "a4", "80_70", "css-align-3 §4.1: `flex-end` outside a flex container is not `end`" },
        { "a5", "80_0", "css-align-3 §4.1: `flex-start` is not `start`, or `right` is not the right edge" },
        { "a6", "0_0", "css-align-3 §4.1: `left` is not the left edge" },
        { "a7", "0_0", "css-align-3 §6.1: `stretch` on a definite size does not fall back to start" },
        { "a8", "80_35", "css-align-3 §6.1: `auto` does not take the container's `align-items`/`justify-items`" },
        { "a9", "-10_0", "css-align-3 §4.4.1.3: an overflowing item is not centred unsafely by default" },
        { "a10", "0_0", "css-align-3 §4.4: `safe` does not start-align an overflowing item" },
        { "a11", "80_0", "css-align-3 §4.1: `start` in an rtl container is not its right edge" },
        { "a12", "0_0", "css-align-3 §4.1: `end` in an rtl container is not its left edge" },
        { "a13", "77_65", "css-align-3 §6.1.5: the margin box is not what is aligned" },
        { "a14", "0_0", "css-align-3 §4.1: a fit-content item's `start` is not flush with the area's start" },
        { "w14", "30", "css-grid-1 §6.2: an auto-width item aligned `start` is not sized as fit-content" },
        { "a15", "35_0", "css-align-3 §4.1: a fit-content flex container is not centred in its area" },
        { "w15", "30", "css-grid-1 §6.2: an auto-width flex container aligned `center` is not fit-content" },
        { "a16", "70_0", "css-align-3 §6.1: `justify-items: end` does not end-align a fit-content item" },
        { "w16", "30", "css-grid-1 §6.2: an item aligned `end` through `auto` is not sized as fit-content" },
        { "a17", "0_35", "css-align-3 §4.1: a fit-content-height item is not centred in its area" },
        { "w17", "100", "css-grid-1 §6.2: an item aligned only on the block axis did not stretch its width" },
        { "h17", "10", "css-grid-1 §6.2: an auto-height item aligned `center` is not fit-content tall" },
        { "a18", "35_0", "css-grid-1 §10.2: two auto inline margins do not split the free space" },
        { "w18", "30", "css-align-3 §6.1: an item with auto inline margins was stretched, not fit-content" },
        { "h18", "80", "css-grid-1 §6.2: auto inline margins changed the item's stretched height" },
        { "a19", "0_70", "css-grid-1 §10.2: an auto top margin does not take the free space above the item" },
        { "h19", "10", "css-align-3 §6.1: an item with an auto block margin was stretched, not fit-content" },
        { "a20", "80_0", "css-grid-1 §10.2: a 20px item's auto left margin does not take the 80px left over" },
        { "h20", "10", "css-grid-1 §6.2: a declared height is not the used one beside an auto margin" },
        { "a21", "0_0", "css-grid-1 §10.2: an auto margin was not zero while its auto row was sized" },
        { "h21", "10", "css-grid-1 §10.2: an auto row did not size to its item's content with the margin as 0" },
    };
    const char *ga_why = NULL; int ga_tt = !!strstr(js, "\"/api/gridalign\"");
    unsigned i;

    fold_row(&ga_tt, &ga_why, ga_tt,
             "NOT REACHED: there is no /api/gridalign record at all, so the document aborted before its fetch");
    for (i = 0; i < COUNTOF(ROWS); i++)
        fold_row(&ga_tt, &ga_why, param_value_is(js, "/api/gridalign", ROWS[i].key, ROWS[i].want), ROWS[i].why);
    const Probe rows[] = {
        { "grid-self-alignment", ga_tt, "/api/gridalign", SESS_EXPLORE, ga_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_gridalign);
