#include "test_forced_rows.h"

/* The rows of the `floatreplaced` document (fixture/floatreplaced.h): each box's border box and offset in the
   viewport, WxH@X_Y; Chrome for Testing 155.0.8059.84 gives every value they expect. */
static void probes_floatreplaced(const char *js, Probe *tab, int *n) {
    static const struct { const char *key, *want, *why; } ROWS[] = {
        { "d", "50x20@100_0", "CSS 2.2 §9.5: a block-level replaced element overlaps the float before it" },
        { "x", "50x20@225_100", "CSS 2.2 §9.5: `auto` margins do not centre a replaced element in the band" },
        { "v", "350x20@0_250", "CSS 2.2 §9.5: a replaced element too wide for the band does not go below the float" },
        { "w", "350x20@0_350", "CSS 2.1 §10.4: a percentage `max-width` resolves against the band, not the block" },
        { "p", "50x60@350_400", "CSS 2.2 §9.5: a replaced element is fitted by its top line, not its border box" },
        { "q", "50x40@100_500", "CSS 2.2 §9.5: a float below a replaced element's border box narrows its band" },
        { "r", "100x60@0_670", "CSS 2.2 §9.5: a replaced element overlaps a float lower beside it" },
        { "s", "400x102@0_700", "CSS 2.1 §10.6.3: a block's height leaves out a replaced child's automatic height" },
        { "t", "50x20@0_710", "CSS 2.2 §8.3.1: a replaced element's margins meet through it" },
        { "u", "90x42@0_745", "CSS 2.2 §9.4.1: a block after a replaced element is not placed below its height" },
    };
    const char *fr_why = NULL; int fr_tt = !!strstr(js, "\"/api/floatreplaced\"");
    unsigned i;

    fold_row(&fr_tt, &fr_why, fr_tt,
             "NOT REACHED: there is no /api/floatreplaced record at all, so the document aborted before its fetch");
    for (i = 0; i < COUNTOF(ROWS); i++)
        fold_row(&fr_tt, &fr_why, param_value_is(js, "/api/floatreplaced", ROWS[i].key, ROWS[i].want), ROWS[i].why);
    const Probe rows[] = {
        { "float-band-replaced", fr_tt, "/api/floatreplaced", SESS_EXPLORE, fr_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_floatreplaced);
