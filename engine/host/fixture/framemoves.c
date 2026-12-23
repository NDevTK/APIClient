#include "test_forced_rows.h"
#include "test_forced_host.h"
#include "core/rendering/rendering.h"

/* The row of the `framemoves` document (fixture/framemoves.h). */
static void probes_framemoves(const char *js, Probe *tab, int *n) {
    const char *why = NULL;
    int tt = 1;

    fold_row(&tt, &why, param_value_only_undriven(js, "/api/framemoves", "bad", "0"),
             "NOT REACHED, or a scrolled window showed a box of the page where it was, or a fixed one elsewhere");
    /* A dev build paints the first, second, fourth and so on of these frames to compare them (rendering.c's
       ur_paints_anyway). */
    fold_row(&tt, &why, tf_result_long(js, "_paintFramesMoved") >= 30,
             "update the rendering step 22 painted again a document whose window alone had scrolled");
    const Probe rows[] = {
        { "frame-moves", tt, "/api/framemoves", SESS_EXPLORE, why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_framemoves);
TF_HOST(framemoves, .docs = TF_HOST_DOCS("framemoves"), .person_world = true, .begin = rendering_shows_frames);
