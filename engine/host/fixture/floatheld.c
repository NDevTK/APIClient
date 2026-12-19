#include "test_forced_rows.h"

/* The rows of the `floatheld` document (fixture/floatheld.h): each box's border box and offset in the viewport,
   WxH@X_Y; Chrome for Testing 155.0.8059.84 gives every value they expect. */
static void probes_floatheld(const char *js, Probe *tab, int *n) {
    static const struct { const char *key, *want, *why; } ROWS[] = {
        { "c1", "400x20@0_10", "CSS 2.2 §9.5: a box beside a held float kept its margin out of its parent's" },
        { "f1", "100x50@0_10", "CSS 2.2 §9.5.1: a held float is not at its parent's top content edge" },
        { "a", "200x20@100_10", "CSS 2.2 §9.5: a box that fits beside a held float is not beside it" },
        { "c2", "400x70@0_100", "CSS 2.2 §9.5: a box below a held float collapsed its margin into its parent's" },
        { "f2", "100x50@0_100", "CSS 2.2 §9.5.1: a held float is not at its parent's top content edge" },
        { "b", "350x20@0_150", "CSS 2.2 §9.5: a box too wide beside a held float does not go below it" },
        { "c3", "400x70@0_205", "CSS 2.2 §9.5: the parent's own margin does not escape when the box goes below" },
        { "f3", "100x50@0_205", "CSS 2.2 §9.5.1: a held float is not at its parent's top content edge" },
        { "c", "350x20@0_255", "CSS 2.2 §9.5: a box too wide beside a held float does not go below it" },
        { "c4", "400x70@0_300", "CSS 2.2 §9.5.2: a box clearing a held float collapsed its margin with its parent's" },
        { "f4", "100x50@0_300", "CSS 2.2 §9.5.1: a held float is not at its parent's top content edge" },
        { "d", "200x20@0_350", "CSS 2.2 §9.5.2: a box clearing a held float is not below it" },
        { "f5", "100x50@0_410", "CSS 2.2 §9.5: an `auto` width beside a held float did not collapse its margin" },
        { "e", "300x20@100_410", "CSS 2.2 §9.5: an `auto` width beside a held float does not fill the band" },
    };
    const char *fh_why = NULL; int fh_tt = !!strstr(js, "\"/api/floatheld\"");
    unsigned i;

    fold_row(&fh_tt, &fh_why, fh_tt,
             "NOT REACHED: there is no /api/floatheld record at all, so the document aborted before its fetch");
    for (i = 0; i < COUNTOF(ROWS); i++)
        fold_row(&fh_tt, &fh_why, param_value_is(js, "/api/floatheld", ROWS[i].key, ROWS[i].want), ROWS[i].why);
    const Probe rows[] = {
        { "float-band-held", fh_tt, "/api/floatheld", SESS_EXPLORE, fh_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_floatheld);
