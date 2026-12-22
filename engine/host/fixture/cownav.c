#include "test_forced_rows.h"

/* The rows of the `cownav` document (fixture/cownav.h): a navigable is looked up in the asking timeline. */
static void probes_cownav(const char *js, Probe *tab, int *n) {
    const char *why = NULL; int tt = 1;
    fold_row(&tt, &why, param_value_is(js, "/api/cownav", "v", "a-cna-true") &&
                            param_value_is(js, "/api/cownav", "v", "b-cnb-true"),
             "NOT REACHED, or a navigable crossed: each arm states `<arm>-cn<arm>-true` (its own frame's body, no "
             "second frame), and one did not");
    fold_row(&tt, &why, param_value_count_of(js, "/api/cownav", "v", "a-cnb-true") == 0 &&
                            param_value_count_of(js, "/api/cownav", "v", "b-cna-true") == 0,
             "an arm's frames[0] answered the frame the other arm created under the same document name");
    const Probe rows[] = {
        { "navigable-registry-per-flow", tt, "/api/cownav", SESS_EXPLORE, why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_cownav);
