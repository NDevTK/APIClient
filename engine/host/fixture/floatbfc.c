#include "test_forced_rows.h"

/* The rows of the `floatbfc` document (fixture/floatbfc.h): each box's border box and offset in the viewport,
   WxH@X_Y; Chrome for Testing 155.0.8059.84 gives every value they expect. */
static void probes_floatbfc(const char *js, Probe *tab, int *n) {
    static const struct { const char *key, *want, *why; } ROWS[] = {
        { "a", "200x20@150_0", "CSS 2.2 §9.5: `auto` margins do not centre a box in the band beside a float" },
        { "b", "200x20@200_100", "CSS 2.2 §9.5: an `auto` left margin does not push a box to the band's right" },
        { "c", "250x20@125_200", "CSS 2.2 §9.5: `auto` margins do not centre a box in the band beside a float" },
        { "f", "100x20@200_300", "CSS 2.2 §9.5: an `rtl` box does not touch the band's right edge" },
        { "g", "350x20@0_450", "CSS 2.2 §9.5: a box too wide for the band does not go below the float" },
        { "h", "200x20@100_550", "CSS 2.2 §9.5.2: a cleared box is not centred in the width below the float" },
        { "k", "250x20@0_650", "CSS 2.2 §9.5: a cleared box does not fit beside a float it does not clear" },
        { "j", "300x20@100_700", "CSS 2.2 §9.5.2: `clear: right` with no right float moved the box" },
    };
    const char *fb_why = NULL; int fb_tt = !!strstr(js, "\"/api/floatbfc\"");
    unsigned i;

    fold_row(&fb_tt, &fb_why, fb_tt,
             "NOT REACHED: there is no /api/floatbfc record at all, so the document aborted before its fetch");
    for (i = 0; i < COUNTOF(ROWS); i++)
        fold_row(&fb_tt, &fb_why, param_value_is(js, "/api/floatbfc", ROWS[i].key, ROWS[i].want), ROWS[i].why);
    const Probe rows[] = {
        { "float-band", fb_tt, "/api/floatbfc", SESS_EXPLORE, fb_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_floatbfc);
