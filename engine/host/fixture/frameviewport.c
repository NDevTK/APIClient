#include "test_forced_rows.h"

/* The rows of the `frameviewport` document (fixture/frameviewport.h). They read the undriven records, the calls
   each frame's own task made: an orphan drive of fvReport runs with no frame's task behind it. */
static void probes_frameviewport(const char *js, Probe *tab, int *n) {
    static const struct { const char *url, *w, *h, *what; } SIZED[] = {
        { "/api/fv-a", "400", "300", "a 400px by 300px frame" },
        { "/api/fv-b", "200", "100", "a 200px by 100px frame inside a 5px border and 7px padding" },
        { "/api/fv-c", "0", "0", "a `display: none` frame, whose container is not being rendered" },
        { "/api/fv-d", "300", "150", "a frame with no author size (CSS 2.1 §10.3.2)" },
        { "/api/fv-e", "633", "144", "a 50% by 20vh frame of the 1280 by 720 display beside its scroll bar" },
    };
    const char *why = NULL, *grow_why = NULL;
    int tt = 1, grow = 1;
    static char buf[5][320];

    for (size_t k = 0; k < COUNTOF(SIZED); k++) {
        snprintf(buf[k], sizeof buf[k], "%s did not report innerWidth %s and innerHeight %s on every undriven %s "
                 "record (core/frame/viewport.c's vp_child_extent)", SIZED[k].what, SIZED[k].w, SIZED[k].h,
                 SIZED[k].url);
        fold_row(&tt, &why, param_undriven_count(js, SIZED[k].url, "w", NULL) > 0,
                 "NOT REACHED: a frame never reported its size (its rendering opportunity or its task)");
        fold_row(&tt, &why, param_value_only_undriven(js, SIZED[k].url, "w", SIZED[k].w) &&
                                param_value_only_undriven(js, SIZED[k].url, "h", SIZED[k].h), buf[k]);
    }
    fold_row(&grow, &grow_why, param_undriven_count(js, "/api/fv-a-resized", "w", "500") > 0,
             "no undriven /api/fv-a-resized record carries innerWidth 500: widening the container to 500px did not "
             "reach the frame's resize steps (the embedder's next paint, then CSSOM View §13.1)");
    const Probe rows[] = {
        { "fv-container-content-box", tt, "/api/fv-a", SESS_EXPLORE, why },
        { "fv-container-resize", grow, "/api/fv-a-resized", SESS_EXPLORE, grow_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_frameviewport);
