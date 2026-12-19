#include "test_forced_rows.h"

/* The rows of the `opensel` document (fixture/opensel.h). open-selection-replaced: the opening arm read a new,
   empty selection after HTML §8.4.1's document open steps, and the document still answers it a task later.
   open-selection-sibling: the arm that never opened the frame document read the selection it kept, in the boot
   script and from a later task. */
static void probes_opensel(const char *js, Probe *tab, int *n) {
    const char *why = NULL, *kwhy = NULL;
    int tt = 1, kt = 1;

    fold_row(&tt, &why, param_value_is(js, "/api/os-open", "n", "1"),
             "NOT REACHED: no /api/os-open?n=1 record, so the opening arm did not report a selection after open()");
    fold_row(&tt, &why, param_value_is(js, "/api/os-open", "s", "0") && param_value_is(js, "/api/os-open", "r", "0"),
             "Selection API §2: the opening arm's selection after open() is the one it held before, or not empty");
    fold_row(&tt, &why, param_value_is(js, "/api/os-open", "k", "1"),
             "the opening arm's document answered another selection a task after open() replaced it");
    fold_row(&kt, &kwhy, param_value_count(js, "/api/os-kept", "s") > 0,
             "NOT REACHED: no /api/os-kept record, so the arm that keeps the frame document did not report");
    fold_row(&kt, &kwhy, param_value_count(js, "/api/os-kept", "s") ==
                         param_value_count_of(js, "/api/os-kept", "s", "1") &&
                         param_value_count(js, "/api/os-kept", "t") ==
                         param_value_count_of(js, "/api/os-kept", "t", "1"),
             "an arm that never called open() read another selection than the one its document held: the opening "
             "arm's replacement reached a flow whose document was never opened");
    const Probe rows[] = {
        { "open-selection-replaced", tt, "osSaved", SESS_EXPLORE, why },
        { "open-selection-sibling", kt, "osSaved", SESS_EXPLORE, kwhy },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_opensel);
