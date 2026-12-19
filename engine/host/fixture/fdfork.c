#include "test_forced_rows.h"

/* The rows of the `fdfork` document (fixture/fdfork.h). formdata-fork-writer: the writing arm read the list its
   append and set made. formdata-fork-sibling: the arm that never wrote the FormData read « (k, base) » in the boot
   script and from a later task. */
static void probes_fdfork(const char *js, Probe *tab, int *n) {
    const char *why = NULL, *kwhy = NULL;
    int tt = 1, kt = 1;

    fold_row(&tt, &why, param_value_count(js, "/api/fd-arm", "t") > 0,
             "NOT REACHED: no /api/fd-arm record, so the writing arm did not report");
    fold_row(&tt, &why, param_value_count(js, "/api/fd-arm", "t") == param_value_count_of(js, "/api/fd-arm", "t", "1-arm-1"),
             "XHR §5's append and set: the writing arm's list is not « (k, arm), (x, 1) »");
    fold_row(&kt, &kwhy, param_value_count(js, "/api/fd-kept", "s") > 0,
             "NOT REACHED: no /api/fd-kept record, so the arm that never writes the FormData did not report");
    fold_row(&kt, &kwhy, param_value_count(js, "/api/fd-kept", "s") == param_value_count_of(js, "/api/fd-kept", "s", "1-base-0") &&
                         param_value_count(js, "/api/fd-kept", "t") == param_value_count_of(js, "/api/fd-kept", "t", "1-base-0"),
             "an arm that never wrote the FormData read another arm's entries: the entry list is shared C state "
             "no flow's delta captures");
    const Probe rows[] = {
        { "formdata-fork-writer", tt, "fdRead", SESS_EXPLORE, why },
        { "formdata-fork-sibling", kt, "fdRead", SESS_EXPLORE, kwhy },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_fdfork);
