#include "test_forced_rows.h"

/* The row of the `thinring` document (fixture/thinring.h). */
static void probes_thinring(const char *js, Probe *tab, int *n) {
    const char *why = NULL; int tt = 1;

    fold_row(&tt, &why, strstr(js, "/api/thinring") != NULL, "NOT REACHED: the frames with the focus rings were not painted");
    fold_row(&tt, &why, param_value_is(js, "/api/thinring", "none", "canvas.canvas"), "a link with no width has a focus ring");
    fold_row(&tt, &why, param_value_is(js, "/api/thinring", "thin", "ring.ring"), "a link a pixel wide has no focus ring");
    const Probe rows[] = { { "thinring", tt, "/api/thinring", SESS_EXPLORE, why } };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_thinring);
