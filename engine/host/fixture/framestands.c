#include "test_forced_rows.h"
#include "test_forced_host.h"
#include "core/rendering/rendering.h"

/* The row of the `framestands` document (fixture/framestands.h). */
static void probes_framestands(const char *js, Probe *tab, int *n) {
    const char *why = NULL;
    int tt = 1;

    fold_row(&tt, &why, strstr(js, "\"/api/framestands\"") != NULL,
             "CSS Animations 1 §4.2: no animationend reached the page, so its frames did not run to the animation's end");
    /* Half a second is 30 frames: a value moves in at most eight, and a dev build paints the first, second, fourth, eighth and
       sixteenth of the others to compare them (rendering.c's ur_shows_last). */
    fold_row(&tt, &why, tf_result_long(js, "_paintFramesStanding") >= 15,
             "update the rendering step 22 painted frames in which no animated value moved");
    const Probe rows[] = {
        { "frame-stands", tt, "/api/framestands", SESS_EXPLORE, why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_framestands);
TF_HOST(framestands, .docs = TF_HOST_DOCS("framestands"), .person_world = true, .begin = rendering_shows_frames);
