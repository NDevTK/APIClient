#include "test_forced_rows.h"

/* The rows of the `untilfound` document (fixture/untilfound.h). */
static void probes_untilfound(const char *js, Probe *tab, int *n) {
    static const char *const WANT[][3] = {
        { "a", "0", "a block hidden until found has the height of its contents" },
        { "b", "0", "a grid with an author's display hidden until found has the height of its contents" },
        { "c", "42", "a box with a height of its own does not keep it" },
        { "d", "0", "the width of the contents reaches a max-content parent" },
        { "e", "0", "a subgrid hidden until found has the height of its contents" },
        { "z", "42", "what follows is not directly below" },
        { "s", "52", "the page is as tall as what is hidden in it" },
        { "at", "c", "a point over the overflow of a hidden element is not that of the box there" },
        { "n", "900", "an element shown again has not the height of its contents" },
    };
    const char *why = NULL; int tt = 1;

    for (size_t i = 0; i < COUNTOF(WANT); i++)
        fold_row(&tt, &why, param_value_is(js, "/api/untilfound", WANT[i][0], WANT[i][1]), WANT[i][2]);
    const Probe rows[] = { { "untilfound", tt, "/api/untilfound", SESS_EXPLORE, why } };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_untilfound);
