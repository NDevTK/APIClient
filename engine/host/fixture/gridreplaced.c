#include "test_forced_rows.h"

/* The rows of the `gridreplaced` document (fixture/gridreplaced.h): each svg's border box and offset,
   WxH@X_Y; Chrome 155.0.8059.84 and Firefox 158.0.1 give every value they expect. */
static void probes_gridreplaced(const char *js, Probe *tab, int *n) {
    static const struct { const char *key, *want, *why; } ROWS[] = {
        { "q1", "100x50@0_0", "css-grid-1 §6.2: a centred viewBox-only item is not the block rules' 100 x 50" },
        { "q2", "100x50@0_0", "css-grid-1 §6.2: a start-aligned viewBox-only item is not its natural 100 x 50" },
        { "q3", "100x50@0_0", "css-grid-1 §6.2: `normal` with a ratio is not sized by the block-level rules" },
        { "q4", "40x20@0_0", "css-grid-1 §6.2: a width and a ratio do not give the natural height" },
        { "q5", "60x30@20_0", "css-grid-1 §6.2: a height and a ratio do not give the width, centred" },
        { "q6", "100x80@0_0", "css-grid-1 §6.2: `stretch` does not fill the 80px row" },
    };
    const char *gr_why = NULL; int gr_tt = !!strstr(js, "\"/api/gridreplaced\"");
    unsigned i;

    fold_row(&gr_tt, &gr_why, gr_tt,
             "NOT REACHED: there is no /api/gridreplaced record at all, so the document aborted before its fetch");
    for (i = 0; i < COUNTOF(ROWS); i++)
        fold_row(&gr_tt, &gr_why, param_value_is(js, "/api/gridreplaced", ROWS[i].key, ROWS[i].want), ROWS[i].why);
    const Probe rows[] = {
        { "grid-replaced-item", gr_tt, "/api/gridreplaced", SESS_EXPLORE, gr_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_gridreplaced);
