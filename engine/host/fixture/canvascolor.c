#include "test_forced_rows.h"

/* The rows of the `canvascolor` document (fixture/canvascolor.h). */
static void probes_canvascolor(const char *js, Probe *tab, int *n) {
    const char *why = NULL; int ok = 1;
    fold_row(&ok, &why, param_value_is(js, "/api/canvascolor", "over", "0b0b71"),
             "the canvas colour of a translucent body background under an image is not that colour over the dark "
             "canvas surface");
    fold_row(&ok, &why, param_value_is(js, "/api/canvascolor", "bare", "121212"),
             "the canvas colour of a dark document with no background is not its canvas surface's");
    const Probe rows[] = {
        { "canvas-color", ok, "/api/canvascolor", SESS_EXPLORE, why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_canvascolor);
