#include "test_forced_rows.h"

/* The row of the `fixedscroll` document (fixture/fixedscroll.h). */
static void probes_fixedscroll(const char *js, Probe *tab, int *n) {
    const char *why = NULL;
    int tt = 1;

    fold_row(&tt, &why, param_value_only_undriven(js, "/api/fixedscroll", "v",
                                                  "start_0_20_20_760_fsI~down_700_20_20_60_fsI~further_730_20_20_30_fsP~"
                                                  "absolute_730_-710_-710_30_fsP~top_0_20_20_760_fsI"),
             "NOT REACHED, or a fixed box, its child or its hit moved with the page");
    const Probe rows[] = { { "fixedscroll", tt, "/api/fixedscroll", SESS_EXPLORE, why } };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_fixedscroll);
