#include "test_forced_rows.h"

/* The rows of the `selfnest` document (fixture/selfnest.h). */
static void probes_selfnest(const char *js, Probe *tab, int *n) {
    const char *why = NULL, *ewhy = NULL; int tt = 1, et = 1;

    fold_row(&tt, &why, param_env_arm_is(js, "/api/sn-src", "d", "1"), "the frame's `src` did not load the page once");
    fold_row(&tt, &why, param_value_is(js, "/api/sn-loc", "d", "1"), "the frame's Location did not load the page once");
    fold_row(&tt, &why, !param_env_arm_is(js, "/api/sn-src", "d", "2") && param_value_count_of(js, "/api/sn-loc", "d", "2") == 0,
             "a page nested in itself was loaded a second level down");
    fold_value_only(&et, &ewhy, js, "/api/sn-end", "w", "https:complete.about:complete",
                    "the refused frame does not hold its about:blank, or the page around it did not load");
    const Probe rows[] = { { "selfnest", tt, "/api/sn-' + snBy", SESS_EXPLORE, why },
                           { "selfnest-end", et, "/api/sn-end", SESS_EXPLORE, ewhy } };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_selfnest);
