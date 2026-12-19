#include "test_forced_rows.h"

/* The rows of the `imgorient` document (fixture/imgorient.h): each value Chrome 155 answered for it. */
static void probes_imgorient(const char *js, Probe *tab, int *n) {
    static const char *const want[][2] = { { "a", "16x24_16x24" }, { "b", "16x24_24x16" }, { "d", "8x12_12x8" },
                                           { "cs", "none" }, { "inh", "none" }, { "set", "none" } };
    const char *why = NULL;
    int tt = 1;

    for (size_t i = 0; i < COUNTOF(want); i++)
        fold_row(&tt, &why, param_value_is(js, "/api/imgorient", want[i][0], want[i][1]),
                 "an /api/imgorient value is not the one Chrome 155 answered (fixture/imgorient.h)");
    const Probe rows[] = { { "image-orientation", tt, "/api/imgorient", SESS_EXPLORE, why } };
    probes_append(tab, n, rows, 1);
}

TF_ROWS(probes_imgorient);
