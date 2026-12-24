#include "test_forced_rows.h"

/* The rows of the `rootcontainer` document (fixture/rootcontainer.h). */
static void probes_rootcontainer(const char *js, Probe *tab, int *n) {
    static const char *const WANT[][3] = {
        { "plain", "300.200.1000.300.hidden.0px", "a body's overflow is not the window's where nothing is contained" },
        { "inline", "285.200.1000.285.hidden.0px", "a body styled by the size of a root that is a query container moves its overflow to the window, or has no style" },
        { "both", "285.200.1000.285.visible.0px", "a root that is a query container on both axes does not size the window by its own overflow" },
        { "gone", "300.200.200.0.visible.0px", "a body that a query on the root hides is laid out" },
        { "width", "285.200.1007.285.visible.7px", "a query on the root does not see the width beside the window's bar" },
        { "unit", "285.200.1000.143.visible.0px", "a container unit of the root is not half of the width beside the window's bar" },
        { "body", "285.200.1000.285.hidden.0px", "a contained body moves its overflow to the window" },
        { "layout", "285.200.1000.285.hidden.0px", "the body of a root with layout containment moves its overflow to the window" },
    };
    const char *why = NULL; int tt = 1;

    for (size_t i = 0; i < COUNTOF(WANT); i++)
        fold_row(&tt, &why, param_value_is(js, "/api/rootcontainer", WANT[i][0], WANT[i][1]), WANT[i][2]);
    const Probe rows[] = { { "rootcontainer", tt, "/api/rootcontainer", SESS_EXPLORE, why } };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_rootcontainer);
