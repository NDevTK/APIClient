#include "test_forced_rows.h"

/* The rows of the `flexpctratio` document (fixture/flexpctratio.h): each canvas's border box, WxH; Chrome for
   Testing 155.0.8059.84 gives every value they expect. */
static void probes_flexpctratio(const char *js, Probe *tab, int *n) {
    static const struct { const char *key, *want, *why; } ROWS[] = {
        { "a", "100x50", "a 50% height under a definite container does not transfer through the ratio" },
        { "b", "300x150", "a 50% height under an `auto` container transferred a size it has no basis for" },
        { "c", "120x60", "a calc() height does not resolve its percentage against the container" },
        { "d", "90x50", "a border-box percentage height keeps its padding in the transferred size" },
        { "e", "100x50", "§4.5's automatic minimum does not take the transferred size suggestion" },
        { "f", "100x50", "a percentage `max-height` does not clamp the transferred cross size" },
        { "g", "100x50", "a percentage `min-height` does not floor the transferred cross size" },
        { "h", "100x50", "a 50% width in a `column` container does not transfer to the main size" },
    };
    const char *fp_why = NULL; int fp_tt = !!strstr(js, "\"/api/flexpctratio\"");
    unsigned i;

    fold_row(&fp_tt, &fp_why, fp_tt,
             "NOT REACHED: there is no /api/flexpctratio record at all, so the document aborted before its fetch");
    for (i = 0; i < COUNTOF(ROWS); i++)
        fold_row(&fp_tt, &fp_why, param_value_is(js, "/api/flexpctratio", ROWS[i].key, ROWS[i].want), ROWS[i].why);
    const Probe rows[] = {
        { "flex-replaced-percentage-cross", fp_tt, "/api/flexpctratio", SESS_EXPLORE, fp_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_flexpctratio);
