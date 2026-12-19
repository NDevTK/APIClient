#include "test_forced_rows.h"
#include "solver/engine.h"

/* The rows of the `childremoverest` document (fixture/childremoverest.h): fixture/removerest.h's rows for an
   el.remove() of the box, which rests inside the call; the sibling arm reads the box in place. */
static void probes_childremoverest(const char *js, Probe *tab, int *n) {
    const char *why = NULL, *kwhy = NULL, *at = strstr(js, "\"sliceOverrunGapWork\":");
    long gap = at ? strtol(at + strlen("\"sliceOverrunGapWork\":"), NULL, 10) : -1;
    int tt = 1, kt = 1;

    fold_row(&tt, &why, param_value_is(js, "/api/cr-done", "c", "100002"),
             "NOT REACHED: no /api/cr-done?c=100002 record, so the removal did not finish with its subtree whole");
    fold_row(&tt, &why, param_value_is(js, "/api/cr-done", "n", "1") && param_value_is(js, "/api/cr-done", "w", "1"),
             "the removing arm still found a removed element by name: the name index kept an entry the removal "
             "took out of the document tree");
    fold_row(&tt, &why, gap >= 0, "the result document carries no `sliceOverrunGapWork`");
    fold_row(&tt, &why, gap >= 0 && gap < ENGINE_QUANTUM_WORK,
             "a turn held the thread for a quantum or more between two offers: an el.remove() of 100,002 elements "
             "ran a walk of its subtree to completion inside the call instead of resting per node");
    fold_row(&kt, &kwhy, param_value_is(js, "/api/cr-kept", "p", "1") && param_value_is(js, "/api/cr-kept", "c", "100002"),
             "NOT REACHED: no /api/cr-kept?p=1&c=100002 record, so the sibling arm did not read the box in place "
             "with its children");
    fold_row(&kt, &kwhy, param_value_is(js, "/api/cr-kept", "n", "1") && param_value_is(js, "/api/cr-kept", "w", "1"),
             "the sibling arm did not find the box's named elements: the removing arm's name-index upkeep reached "
             "a flow whose tree still holds them");
    const Probe rows[] = {
        { "childnode-remove-rests", tt, "crBox.remove()", SESS_EXPLORE, why },
        { "childnode-remove-sibling-tree", kt, "crBox.remove()", SESS_EXPLORE, kwhy },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_childremoverest);
