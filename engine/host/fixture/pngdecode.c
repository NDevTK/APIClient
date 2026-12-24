#include "test_forced_rows.h"
#include "test_forced_host.h"
#include "core/rendering/rendering.h"

/* The rows of the `pngdecode` document (fixture/pngdecode.h): both worlds read Chrome's pixels, and the paint rested between the
   rest units of the decode, 128 KiB of its work each (core/image/image_decoder.c). */
static void probes_pngdecode(const char *js, Probe *tab, int *n) {
    static const char PIXELS[] = "0,0,232,200,190,115";
    const long rests = tf_result_long(js, "_layoutPaintDecodeRests");
    const char *plain_why = NULL, *other_why = NULL, *rests_why = NULL;
    int plain = 1, other = 1, rested = 1;

    fold_row(&plain, &plain_why, param_value_is(js, "/api/pngdecode/plain", "p", PIXELS),
             "NOT REACHED: the unforced world's canvas did not read the image's pixels back as Chrome does");
    fold_row(&other, &other_why, param_value_is(js, "/api/pngdecode/other", "p", PIXELS),
             "NOT REACHED: the fragment's world did not read the image's pixels back as Chrome does");
    fold_row(&rested, &rests_why, rests >= 23040000 / 131072,
             "update the rendering step 22 decoded the image without resting between its rest units");
    const Probe rows[] = {
        { "png-decode-pixels", plain, "/api/pngdecode/plain", SESS_EXPLORE, plain_why },
        { "png-decode-fork", other, "/api/pngdecode/other", SESS_EXPLORE, other_why },
        { "png-decode-rests", rested, "/api/pngdecode/plain", SESS_EXPLORE, rests_why },
    };
    probes_append(tab, n, rows, 3);
}

TF_ROWS(probes_pngdecode);
/* Its paint is what it measures, so its frames are shown. */
TF_HOST(pngdecode, .docs = TF_HOST_DOCS("pngdecode"), .begin = rendering_shows_frames);
