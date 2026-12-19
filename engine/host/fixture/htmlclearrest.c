#include "test_forced_rows.h"
#include "solver/engine.h"

/* The rows of the `htmlclearrest` document (fixture/htmlclearrest.h). innerhtml-clear-rests: the setting arm's
   innerHTML over the box, whose one child holds 100,002 elements, rests inside the setter (`sliceOverrunGapWork`
   under one quantum), and the arm then reads one `<b>` child, the inner div detached and both names absent.
   innerhtml-clear-sibling-tree: the sibling arm reads the inner div in place with its children and both names
   present. */
static void probes_htmlclearrest(const char *js, Probe *tab, int *n) {
    const char *why = NULL, *kwhy = NULL, *at = strstr(js, "\"sliceOverrunGapWork\":");
    long gap = at ? strtol(at + strlen("\"sliceOverrunGapWork\":"), NULL, 10) : -1;
    int tt = 1, kt = 1;

    fold_row(&tt, &why, param_value_is(js, "/api/hc-done", "c", "1") && param_value_is(js, "/api/hc-done", "t", "1") &&
             param_value_is(js, "/api/hc-done", "o", "1"),
             "NOT REACHED: no /api/hc-done?c=1&t=1&o=1 record, so the setter did not finish with the parsed `<b>` "
             "as the box's one child and the inner div removed");
    fold_row(&tt, &why, param_value_is(js, "/api/hc-done", "n", "1") && param_value_is(js, "/api/hc-done", "w", "1"),
             "the setting arm still found a removed element by name: the name index kept an entry replace all took "
             "out of the document tree");
    fold_row(&tt, &why, gap >= 0, "the result document carries no `sliceOverrunGapWork`");
    fold_row(&tt, &why, gap >= 0 && gap < ENGINE_QUANTUM_WORK,
             "a turn held the thread for a quantum or more between two offers: an innerHTML over a subtree of "
             "100,002 elements removed it inside one step instead of resting per node");
    fold_row(&kt, &kwhy, param_value_is(js, "/api/hc-kept", "p", "1") && param_value_is(js, "/api/hc-kept", "c", "100002"),
             "NOT REACHED: no /api/hc-kept?p=1&c=100002 record, so the sibling arm did not read the inner div in "
             "place with its children");
    fold_row(&kt, &kwhy, param_value_is(js, "/api/hc-kept", "n", "1") && param_value_is(js, "/api/hc-kept", "w", "1"),
             "the sibling arm did not find the inner div's named elements: the setting arm's name-index upkeep "
             "reached a flow whose tree still holds them");
    const Probe rows[] = {
        { "innerhtml-clear-rests", tt, "hcBox", SESS_EXPLORE, why },
        { "innerhtml-clear-sibling-tree", kt, "hcBox", SESS_EXPLORE, kwhy },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_htmlclearrest);
