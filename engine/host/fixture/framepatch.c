#include "test_forced_rows.h"
#include "test_forced_host.h"
#include "core/rendering/rendering.h"

/* The row of the `framepatch` document (fixture/framepatch.h). */
static void probes_framepatch(const char *js, Probe *tab, int *n) {
    const char *why = NULL;
    int tt = 1;

    fold_row(&tt, &why, param_value_only_undriven(js, "/api/framepatch", "bad", "0"),
             "NOT REACHED, or a box whose colour an animation moved was shown with another, or in front of what covers it");
    /* A dev build paints the first, second, fourth and so on of these frames whole to compare them (rendering.c's ur_publish). */
    fold_row(&tt, &why, tf_result_long(js, "_paintFramesPatched") >= 36,
             "update the rendering step 22 painted a document whole of which one element's ink had changed");
    const Probe rows[] = {
        { "frame-patch", tt, "/api/framepatch", SESS_EXPLORE, why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_framepatch);
TF_HOST(framepatch, .docs = TF_HOST_DOCS("framepatch"), .person_world = true, .begin = rendering_shows_frames);
