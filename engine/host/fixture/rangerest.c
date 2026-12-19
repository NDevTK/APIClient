#include "test_forced_rows.h"
#include "solver/engine.h"

/* The rows of the `rangerest` document (fixture/rangerest.h). range-extract-rests: the extracting arm's
   extractContents of a range selecting the box of 100,002 elements rests inside the call (`sliceOverrunGapWork`
   under one quantum), and the arm then reads the box in the returned fragment whole, both names absent and the
   range collapsed. range-extract-sibling-tree: the sibling arm reads the box in place and both names present. */
static void probes_rangerest(const char *js, Probe *tab, int *n) {
    const char *why = NULL, *kwhy = NULL, *at = strstr(js, "\"sliceOverrunGapWork\":");
    long gap = at ? strtol(at + strlen("\"sliceOverrunGapWork\":"), NULL, 10) : -1;
    int tt = 1, kt = 1;

    fold_row(&tt, &why, param_value_is(js, "/api/rg-done", "p", "1") && param_value_is(js, "/api/rg-done", "c", "100002"),
             "NOT REACHED: no /api/rg-done?p=1&c=100002 record, so the extraction did not finish with the box whole "
             "in the fragment");
    fold_row(&tt, &why, param_value_is(js, "/api/rg-done", "n", "1") && param_value_is(js, "/api/rg-done", "w", "1"),
             "the extracting arm still found a removed element by name: the name index kept an entry the extraction "
             "took out of the document tree");
    fold_row(&tt, &why, param_value_is(js, "/api/rg-done", "k", "1"),
             "DOM §5.6 extract step 15: the range is not collapsed after the extraction");
    fold_row(&tt, &why, gap >= 0, "the result document carries no `sliceOverrunGapWork`");
    fold_row(&tt, &why, gap >= 0 && gap < ENGINE_QUANTUM_WORK,
             "a turn held the thread for a quantum or more between two offers: an extractContents of 100,002 "
             "elements removed them inside one step instead of resting per node");
    fold_row(&kt, &kwhy, param_value_is(js, "/api/rg-kept", "p", "1") && param_value_is(js, "/api/rg-kept", "c", "100002"),
             "NOT REACHED: no /api/rg-kept?p=1&c=100002 record, so the sibling arm did not read the box in place "
             "with its children");
    fold_row(&kt, &kwhy, param_value_is(js, "/api/rg-kept", "n", "1") && param_value_is(js, "/api/rg-kept", "w", "1"),
             "the sibling arm did not find the box's named elements: the extracting arm's name-index upkeep reached "
             "a flow whose tree still holds them");
    const Probe rows[] = {
        { "range-extract-rests", tt, "rgBox", SESS_EXPLORE, why },
        { "range-extract-sibling-tree", kt, "rgBox", SESS_EXPLORE, kwhy },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_rangerest);
