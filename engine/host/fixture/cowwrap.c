#include "test_forced_rows.h"

/* The rows of the `cowwrap` document (fixture/cowwrap.h): a wrapper's realm is no flow's choice. */
static void probes_cowwrap(const char *js, Probe *tab, int *n) {
    const char *why = NULL; int tt = 1;
    fold_row(&tt, &why, param_value_is(js, "/api/cowwrap", "v", "a-true-true-true-true") &&
                            param_value_is(js, "/api/cowwrap", "v", "b-true-true-true-true"),
             "NOT REACHED, or a wrapper crossed: each arm states `<arm>-true-true-true-true` (its own moved Text and "
             "the other arm's Text in the top realm, the frame's body in the frame's realm, an unregistered id "
             "null), and one did not");
    fold_row(&tt, &why, param_value_count_of(js, "/api/cowwrap", "v", "a-true-false-true-true") == 0 &&
                            param_value_count_of(js, "/api/cowwrap", "v", "b-true-false-true-true") == 0,
             "an arm got a frame-realm wrapper for a Text that never left its top document: the other arm's move "
             "chose the realm of the wrapper the identity table hands every flow");
    const Probe rows[] = {
        { "wrapper-realm-per-flow", tt, "/api/cowwrap", SESS_EXPLORE, why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_cowwrap);
