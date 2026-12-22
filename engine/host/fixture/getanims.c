#include "test_forced_rows.h"

/* The rows of the `getanims` document (fixture/getanims.h): Web Animations' `getAnimations({ subtree: true })`
   over an animated `<svg>`, answering its CSS animations. */
static void probes_getanims(const char *js, Probe *tab, int *n) {
    const char *ga_why = NULL; int ga_tt = 1;
    fold_row(&ga_tt, &ga_why, !!strstr(js, "\"/api/getanims\""),
             "NOT REACHED: no /api/getanims record, so the document aborted before its fetch");
    fold_row(&ga_tt, &ga_why, param_value_is(js, "/api/getanims", "n", "2") &&
                              param_value_count_of(js, "/api/getanims", "e", "TypeError") == 0,
             "Web Animations: `getAnimations({ subtree: true })` on an svg whose subtree runs two CSS animations did "
             "not answer both of them");
    const Probe rows[] = {
        { "get-animations", ga_tt, "/api/getanims", SESS_EXPLORE, ga_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_getanims);
