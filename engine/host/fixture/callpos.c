#include "test_forced_rows.h"

/* The row of the `callpos` document (fixture/callpos.h). */
static void probes_callpos(const char *js, Probe *tab, int *n) {
    const char *why = NULL;
    int tt = 1;

    fold_row(&tt, &why, param_value_only_undriven(js, "/api/cp-done", "p",
                 "1:3,1:5,1:7,1:6,1:4,1:6,1:8,1:3,1:3,1:3,1:3,1:5,1:3,1:1,"
                 "1:4,1:4,1:6,1:1,1:1,1:4,1:2,1:5,1:9,1:20,1:11,1:7,1:3,2:2"),
             "NOT REACHED, or a form of call stands elsewhere in a stack");
    const Probe rows[] = { { "call-position", tt, "/api/cp-done", SESS_EXPLORE, why } };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_callpos);
