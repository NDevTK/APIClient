#include "test_forced_rows.h"

/* The rows of the `cowattrgen` document (fixture/cowattrgen.h): a live collection answers its own flow's tree. */
static void probes_cowattrgen(const char *js, Probe *tab, int *n) {
    const char *why = NULL; int tt = 1;
    fold_row(&tt, &why, param_value_is(js, "/api/cowattrgen", "v", "a-011-gka") &&
                            param_value_is(js, "/api/cowattrgen", "v", "b-011-gkb"),
             "NOT REACHED, or a member crossed: each arm states `<arm>-011-gk<arm>` (no member before the fork, its "
             "own after), and one did not");
    fold_row(&tt, &why, param_value_count_of(js, "/api/cowattrgen", "v", "a-012-gka") == 0 &&
                            param_value_count_of(js, "/api/cowattrgen", "v", "b-012-gka") == 0 &&
                            param_value_count_of(js, "/api/cowattrgen", "v", "a-011-gkb") == 0 &&
                            param_value_count_of(js, "/api/cowattrgen", "v", "b-011-gka") == 0,
             "an arm's collection counted or answered the element the other arm gave the class");
    const Probe rows[] = {
        { "collection-cache-per-flow", tt, "/api/cowattrgen", SESS_EXPLORE, why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_cowattrgen);
