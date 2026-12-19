#include "test_forced_rows.h"
#include "solver/engine.h"

/* The rows of the `fragrest` document (fixture/fragrest.h). fragment-append-rests: the appending arm's
   appendChild of a fragment holding the box of 100,002 elements rests inside the call (`sliceOverrunGapWork`
   under one quantum), and the arm then reads the box in the target whole, the fragment empty and both names
   present. fragment-append-sibling-tree: the sibling arm reads the box in the fragment and both names absent. */
static void probes_fragrest(const char *js, Probe *tab, int *n) {
    const char *why = NULL, *kwhy = NULL, *at = strstr(js, "\"sliceOverrunGapWork\":");
    long gap = at ? strtol(at + strlen("\"sliceOverrunGapWork\":"), NULL, 10) : -1;
    int tt = 1, kt = 1;

    fold_row(&tt, &why, param_value_is(js, "/api/fr-done", "p", "1") && param_value_is(js, "/api/fr-done", "c", "100002"),
             "NOT REACHED: no /api/fr-done?p=1&c=100002 record, so the insert did not finish with the box whole in "
             "the target");
    fold_row(&tt, &why, param_value_is(js, "/api/fr-done", "f", "0"),
             "DOM §4.2.3 insert step 4: the fragment still holds a child after its insert");
    fold_row(&tt, &why, param_value_is(js, "/api/fr-done", "n", "1") && param_value_is(js, "/api/fr-done", "w", "1"),
             "the appending arm did not find the inserted box's named elements: the name index missed an element "
             "the insert put in the document tree");
    fold_row(&tt, &why, gap >= 0, "the result document carries no `sliceOverrunGapWork`");
    fold_row(&tt, &why, gap >= 0 && gap < ENGINE_QUANTUM_WORK,
             "a turn held the thread for a quantum or more between two offers: an appendChild of a fragment of "
             "100,002 elements ran a walk of its children's subtrees inside the call instead of resting per node");
    fold_row(&kt, &kwhy, param_value_is(js, "/api/fr-kept", "p", "1") && param_value_is(js, "/api/fr-kept", "c", "100002"),
             "NOT REACHED: no /api/fr-kept?p=1&c=100002 record, so the sibling arm did not read the box in the "
             "fragment with its children");
    fold_row(&kt, &kwhy, param_value_is(js, "/api/fr-kept", "n", "1") && param_value_is(js, "/api/fr-kept", "w", "1"),
             "the sibling arm found the box's named elements: the appending arm's name-index upkeep reached a flow "
             "whose tree does not hold them");
    const Probe rows[] = {
        { "fragment-append-rests", tt, "frBox", SESS_EXPLORE, why },
        { "fragment-append-sibling-tree", kt, "frBox", SESS_EXPLORE, kwhy },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_fragrest);
