#include "test_forced_rows.h"
#include "test_forced_host.h"
#include "core/rendering/rendering.h"

/* The rows of the `paintrest` document (fixture/paintrest.h). */
static void probes_paintrest(const char *js, Probe *tab, int *n) {
    /* Update the rendering step 22's rests between CSS 2.1 §E.2's offers, read from the counter
       core/rendering/rendering.c raises where its paint yields. */
    const char *rests = strstr(js, "\"_layoutPaintRests\":");
    long nrests = tf_result_long(js, "_layoutPaintRests");
    const char *pr_why = NULL; int pr_tt = 1;

    fold_row(&pr_tt, &pr_why, !!strstr(js, "\"/api/paintrest\""),
             "NOT REACHED: there is no /api/paintrest record at all, so the document aborted before its fetch");
    fold_row(&pr_tt, &pr_why, rests != NULL,
             "the result document carries no `_layoutPaintRests` row from solver/metrics/layout.def");
    fold_row(&pr_tt, &pr_why, nrests >= 1,
             "update the rendering step 22 painted about two hundred CSS 2.1 §E.2 offers without a rest, so its "
             "paint ran to completion in one activation instead of yielding between offers");
    const Probe rows[] = {
        { "paint-rests", pr_tt, "/api/paintrest", SESS_EXPLORE, pr_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_paintrest);
/* Its paint is what it measures, so its frames are shown. */
TF_HOST(paintrest, .docs = TF_HOST_DOCS("paintrest"), .begin = rendering_shows_frames);
