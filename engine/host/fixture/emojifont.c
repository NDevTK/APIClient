#include "test_forced_rows.h"
#include "test_forced_host.h"
#include "core/rendering/rendering.h"

/* The rows of the `emojifont` document (fixture/emojifont.h): each text's width and the painted pictures. */
static void probes_emojifont(const char *js, Probe *tab, int *n) {
    const char *width_why = NULL, *paint_why = NULL;
    int width = 1, paint = 1;

    fold_row(&width, &width_why, param_value_is(js, "/api/emoji", "w", "22,12,16.5,44,16.765625,22,44,38.765625,22,44"),
             "NOT REACHED: the texts are not as wide as Chrome's, 22,12,16.5,44,16.765625,22,44,38.765625,22,44");
    fold_row(&paint, &paint_why, param_value_is(js, "/api/emojipx", "v", "OK"),
             "a picture's pixel is not Chrome's (the record carries BAD with each point, its color and ours)");
    {
        const Probe rows[] = {
            { "emoji-width", width, "/api/emoji", SESS_EXPLORE, width_why },
            { "emoji-paint", paint, "/api/emojipx", SESS_EXPLORE, paint_why },
        };

        probes_append(tab, n, rows, (int)COUNTOF(rows));
    }
}

TF_ROWS(probes_emojifont);

TF_HOST(emojifont, .docs = TF_HOST_DOCS("emojifont"), .begin = rendering_shows_frames);
