#include "test_forced_rows.h"
#include "test_forced_host.h"
#include "core/rendering/rendering.h"

/* The row of the `framescroll` document (fixture/framescroll.h). */
static void probes_framescroll(const char *js, Probe *tab, int *n) {
    const char *why = NULL;
    int tt = 1;

    fold_row(&tt, &why, param_value_only_undriven(js, "/api/framescroll", "bad", "0"),
             "NOT REACHED, or a scrolled container's contents stood or were cut elsewhere than its scroll position puts them");
    /* A dev build paints the first, second, fourth and so on of these frames to compare them (rendering.c's
       ur_paints_anyway). */
    fold_row(&tt, &why, tf_result_long(js, "_paintFramesMoved") >= 30,
             "update the rendering step 22 painted again a document whose scroll containers alone had scrolled");
    const Probe rows[] = {
        { "frame-scroll", tt, "/api/framescroll", SESS_EXPLORE, why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_framescroll);
TF_HOST(framescroll, .docs = TF_HOST_DOCS("framescroll"), .person_world = true, .begin = rendering_shows_frames);
