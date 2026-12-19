#include "test_forced_rows.h"

/* The rows of the `gridcontain` document (fixture/gridcontain.h): each grid container's border box and offset in
   the viewport, WxH@X_Y; Chrome for Testing 155.0.8059.84 gives every value they expect. */
static void probes_gridcontain(const char *js, Probe *tab, int *n) {
    static const struct { const char *key, *want, *why; } ROWS[] = {
        { "a", "90x10@0_0", "css-contain-2 §3.2: a contained grid is not as wide as its fixed tracks and gap" },
        { "b", "40x10@0_50", "css-contain-2 §3.2: a contained grid's `auto` and `1fr` tracks are not empty" },
        { "c", "110x10@0_100", "css-contain-2 §3.2: a contained grid's `minmax()` track is not its fixed minimum" },
        { "d", "7x10@0_150", "css-contain-2 §3.2: a contained grid lost the columns its areas add" },
        { "e", "250x10@0_200", "css-grid-1 §5.2: an uncontained grid is not as wide as its items' tracks" },
        { "f", "100x55@0_250", "css-contain-2 §3.1: a size-contained grid's height is not its rows and gap" },
        { "g", "30x15@0_300", "css-contain-2 §3.1: a grid contained on both axes is not its explicit tracks" },
    };
    const char *gc_why = NULL; int gc_tt = !!strstr(js, "\"/api/gridcontain\"");
    unsigned i;

    fold_row(&gc_tt, &gc_why, gc_tt,
             "NOT REACHED: there is no /api/gridcontain record at all, so the document aborted before its fetch");
    for (i = 0; i < COUNTOF(ROWS); i++)
        fold_row(&gc_tt, &gc_why, param_value_is(js, "/api/gridcontain", ROWS[i].key, ROWS[i].want), ROWS[i].why);
    const Probe rows[] = {
        { "grid-inline-size-containment", gc_tt, "/api/gridcontain", SESS_EXPLORE, gc_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_gridcontain);
