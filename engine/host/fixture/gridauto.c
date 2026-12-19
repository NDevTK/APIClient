#include "test_forced_rows.h"

/* The rows of the `gridauto` document (fixture/gridauto.h): each item's border box and offset, WxH@X_Y;
   Chrome for Testing 155.0.8059.84 gives every value they expect. */
static void probes_gridauto(const char *js, Probe *tab, int *n) {
    static const struct { const char *key, *want, *why; } ROWS[] = {
        { "a1", "40x10@60_0", "css-grid-1 §7.6: an implicit column past a 20px explicit one is not 40px" },
        { "a2", "10x10@30_0", "css-grid-1 §7.6: `10px 20px` does not repeat forwards to a third 10px column" },
        { "a3", "20x10@40_0", "css-grid-1 §7.6: `10px 20px` does not repeat forwards to a fourth 20px column" },
        { "a4", "30x10@90_0", "css-grid-1 §7.6: the pattern does not start at the first track past the list" },
        { "a5", "100x10@112_0", "css-grid-1 §7.6: a calc() implicit column is not resolved against the grid" },
        { "a6", "50x50@0_50", "css-grid-1 §7.6: `minmax(0px, 1fr)` implicit rows do not share 100px" },
        { "a7", "100x10@100_0", "css-grid-1 §6.6: a fixed implicit minimum gave a wide item an automatic one" },
        { "a8", "40x10@50_0", "css-grid-1 §7.1: an area-made column is not sized by grid-auto-columns" },
    };
    const char *ga_why = NULL; int ga_tt = !!strstr(js, "\"/api/gridauto\"");
    unsigned i;

    fold_row(&ga_tt, &ga_why, ga_tt,
             "NOT REACHED: there is no /api/gridauto record at all, so the document aborted before its fetch");
    for (i = 0; i < COUNTOF(ROWS); i++)
        fold_row(&ga_tt, &ga_why, param_value_is(js, "/api/gridauto", ROWS[i].key, ROWS[i].want), ROWS[i].why);
    const Probe rows[] = {
        { "grid-implicit-tracks", ga_tt, "/api/gridauto", SESS_EXPLORE, ga_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_gridauto);
