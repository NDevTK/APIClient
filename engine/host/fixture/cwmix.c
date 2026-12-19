#include "test_forced_rows.h"

/* The rows of the `cwmix` document (fixture/cwmix.h): a modelled close request closed the modal dialog and
   left the parsed one open, and none closed the parsed one, whose close watcher is disabled. */
static void probes_cwmix(const char *js, Probe *tab, int *n) {
    const char *why = NULL; int tt = 1;
    fold_row(&tt, &why, !!strstr(js, "\"/api/cwmix\""),
             "NOT REACHED: there is no /api/cwmix record, so no modelled close request closed the modal dialog or "
             "the document aborted");
    fold_row(&tt, &why, param_value_is(js, "/api/cwmix", "a", "true"),
             "HTML §6.10.2: closing the modal dialog also closed the parsed non-modal one in its group");
    fold_row(&tt, &why, !strstr(js, "\"/api/cwmix-a\""),
             "HTML §4.11.4: a close request closed the parsed non-modal dialog, whose close watcher's get enabled "
             "state is false");
    const Probe rows[] = {
        { "cwmix-disabled-watcher", tt, "/api/cwmix", SESS_EXPLORE, why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_cwmix);
