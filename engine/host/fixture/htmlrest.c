#include "test_forced_rows.h"
#include "solver/engine.h"

/* The rows of the `htmlrest` document (fixture/htmlrest.h). innerhtml-rests: the setting arm's innerHTML of a
   box of 100,002 elements into the empty target rests inside the setter (`sliceOverrunGapWork` under one
   quantum), and the arm then reads the box in the target whole and both names present. innerhtml-sibling-tree:
   the sibling arm, which can run while the first is parked mid-setter, reads the target empty and both names
   absent. */
static void probes_htmlrest(const char *js, Probe *tab, int *n) {
    const char *why = NULL, *kwhy = NULL, *at = strstr(js, "\"sliceOverrunGapWork\":");
    long gap = at ? strtol(at + strlen("\"sliceOverrunGapWork\":"), NULL, 10) : -1;
    int tt = 1, kt = 1;

    fold_row(&tt, &why, param_value_is(js, "/api/hr-done", "p", "1") && param_value_is(js, "/api/hr-done", "c", "100002"),
             "NOT REACHED: no /api/hr-done?p=1&c=100002 record, so the setter did not finish with the box whole in "
             "the target");
    fold_row(&tt, &why, param_value_is(js, "/api/hr-done", "n", "1") && param_value_is(js, "/api/hr-done", "w", "1"),
             "the setting arm did not find the inserted box's named elements: the name index missed an element "
             "replace all's insert put in the document tree");
    fold_row(&tt, &why, gap >= 0, "the result document carries no `sliceOverrunGapWork`");
    fold_row(&tt, &why, gap >= 0 && gap < ENGINE_QUANTUM_WORK,
             "a turn held the thread for a quantum or more between two offers: an innerHTML of a box of 100,002 "
             "elements placed it inside one step instead of resting per node");
    fold_row(&kt, &kwhy, param_value_is(js, "/api/hr-kept", "t", "0"),
             "NOT REACHED: no /api/hr-kept?t=0 record, so the sibling arm did not read the target empty");
    fold_row(&kt, &kwhy, param_value_is(js, "/api/hr-kept", "n", "1") && param_value_is(js, "/api/hr-kept", "w", "1"),
             "the sibling arm found the box's named elements: the setting arm's name-index upkeep reached a flow "
             "whose tree does not hold them");
    const Probe rows[] = {
        { "innerhtml-rests", tt, "hrTarget", SESS_EXPLORE, why },
        { "innerhtml-sibling-tree", kt, "hrTarget", SESS_EXPLORE, kwhy },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_htmlrest);
