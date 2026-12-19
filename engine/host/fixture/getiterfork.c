#include "test_forced_rows.h"

/* The rows of the `getiterfork` document (fixture/getiterfork.h): each arm of the branch inside the @@iterator
   body, which runs as GetIteratorFromMethod's call while Array.from waits on it, reaches its own fetch. */
static void probes_getiterfork(const char *js, Probe *tab, int *n) {
    const char *ga_why = NULL, *gp_why = NULL;
    int ga_tt = 1, gp_tt = 1;
    fold_row(&ga_tt, &ga_why, param_value_is(js, "/api/gif", "v", "gifA"),
             "NOT REACHED: no /api/gif record carries v=gifA, so the arm of gifIter where the fragment is '#gif' "
             "never returned its iterator to Array.from");
    fold_row(&gp_tt, &gp_why, param_value_is(js, "/api/gif", "v", "gifP"),
             "NOT REACHED: no /api/gif record carries v=gifP, so the arm of gifIter where the fragment is not '#gif' "
             "never returned its iterator to Array.from");
    const Probe rows[] = {
        { "gif-arm-hash", ga_tt, "gifIter", SESS_EXPLORE, ga_why },
        { "gif-arm-plain", gp_tt, "gifIter", SESS_EXPLORE, gp_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_getiterfork);
