#include "test_forced_rows.h"
#include "solver/engine.h"

/* The rows of the `shadowattachrest` document (fixture/shadowattachrest.h). attachshadow-rests: the attaching
   arm's attachShadow over a declarative shadow root of 100,002 children rests inside the call
   (`sliceOverrunGapWork` under one quantum), and the arm then reads the same root returned and empty, the span
   unassigned, the first child detached and a second call's "NotSupportedError". attachshadow-sibling-tree: the
   sibling arm reads the root's children in place and the span assigned. */
static void probes_shadowattachrest(const char *js, Probe *tab, int *n) {
    const char *why = NULL, *kwhy = NULL, *at = strstr(js, "\"sliceOverrunGapWork\":");
    long gap = at ? strtol(at + strlen("\"sliceOverrunGapWork\":"), NULL, 10) : -1;
    int tt = 1, kt = 1;

    fold_row(&tt, &why, param_value_is(js, "/api/sa-done", "s", "1") && param_value_is(js, "/api/sa-done", "c", "0"),
             "NOT REACHED: no /api/sa-done?s=1&c=0 record, so attachShadow did not return the declarative shadow "
             "root with no children (DOM §4.9 attach a shadow root steps 4.3 and 4.5)");
    fold_row(&tt, &why, param_value_is(js, "/api/sa-done", "w", "1") && param_value_is(js, "/api/sa-done", "a", "1") &&
             param_value_is(js, "/api/sa-done", "p", "1"),
             "DOM §4.2.3 remove steps 7-10: the removed slot still has a parent, or the span is still assigned to it");
    fold_row(&tt, &why, param_value_is(js, "/api/sa-done", "t", "NotSupportedError"),
             "DOM §4.9 attach a shadow root step 4.4: a second attachShadow did not throw step 4.2's "
             "\"NotSupportedError\", so the root's declarative is still true");
    fold_row(&tt, &why, gap >= 0, "the result document carries no `sliceOverrunGapWork`");
    fold_row(&tt, &why, gap >= 0 && gap < ENGINE_QUANTUM_WORK,
             "a turn held the thread for a quantum or more between two offers: an attachShadow over a declarative "
             "shadow root of 100,002 children removed them inside one step instead of resting per node");
    fold_row(&kt, &kwhy, param_value_is(js, "/api/sa-kept", "c", "100002") && param_value_is(js, "/api/sa-kept", "a", "1"),
             "NOT REACHED: no /api/sa-kept?c=100002&a=1 record, so the sibling arm did not read the shadow root's "
             "children in place and the span assigned");
    const Probe rows[] = {
        { "attachshadow-rests", tt, "saHost", SESS_EXPLORE, why },
        { "attachshadow-sibling-tree", kt, "saHost", SESS_EXPLORE, kwhy },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_shadowattachrest);
