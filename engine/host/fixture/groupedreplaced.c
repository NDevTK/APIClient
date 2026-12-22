#include "test_forced_rows.h"

/* The row of the `groupedreplaced` document (fixture/groupedreplaced.h). */
static void probes_groupedreplaced(const char *js, Probe *tab, int *n) {
    const char *why = NULL;
    int tt = 1;

    fold_row(&tt, &why, param_value_only_undriven(js, "/api/groupedreplaced", "v", "grey_grey_grey_grey"),
             "a replaced box on the line of a box painted as its own layer is painted outside that layer, or twice");
    const Probe rows[] = { { "grouped-replaced", tt, "/api/groupedreplaced", SESS_EXPLORE, why } };
    probes_append(tab, n, rows, 1);
}

TF_ROWS(probes_groupedreplaced);
