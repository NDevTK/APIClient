#include "test_forced_rows.h"
#include "test_forced_host.h"
#include "core/rendering/rendering.h"

/* The rows of the `paintdecode` document (fixture/paintdecode.h): the image loaded at its natural width, its paint
   rested between every two of the decode's 43 rest units (691,254 bytes over 16 KiB units), and the decode spans
   counted every byte once beside the load's header pass of one unit. */
static void probes_paintdecode(const char *js, Probe *tab, int *n) {
    const long rests = tf_result_long(js, "_layoutPaintDecodeRests");
    const long spans = tf_result_long(js, "twImageDecodeSpans");
    const long bytes = tf_result_long(js, "twImageDecodeBytes");
    const char *why = NULL;
    int tt = 1;

    fold_row(&tt, &why, param_value_is(js, "/api/paintdecode", "w", "480"),
             "NOT REACHED: there is no /api/paintdecode record naming the image's natural width 480");
    fold_row(&tt, &why, rests >= 42,
             "update the rendering step 22 decoded the image without resting between its rest units");
    fold_row(&tt, &why, spans >= 44 && bytes >= 16384 + 691254,
             "the decode spans did not count each of the image's bytes and each rest unit as the decode ran");
    const Probe rows[] = { { "paint-decode-rests", tt, "/api/paintdecode", SESS_EXPLORE, why } };
    probes_append(tab, n, rows, 1);
}

TF_ROWS(probes_paintdecode);
/* Its paint is what it measures, so its frames are shown. */
TF_HOST(paintdecode, .docs = TF_HOST_DOCS("paintdecode"), .begin = rendering_shows_frames);
