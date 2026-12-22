#include "test_forced_rows.h"

/* The row of the `svguse` document (fixture/svguse.h). */
static void probes_svguse(const char *js, Probe *tab, int *n) {
    const char *why = NULL;
    int tt = 1;

    fold_row(&tt, &why, param_value_only_undriven(js, "/api/svguse", "v",
             "000000_abcdef_fedcba_334455_0000fe_ff0000_00f0f0_0a0b0c_0c0b0a_123456_445566_000000_00ff00_ffffff_ffffff"),
             "a referenced element is not painted with what it inherits from its use element");
    const Probe rows[] = { { "svg-use-inherits", tt, "/api/svguse", SESS_EXPLORE, why } };
    probes_append(tab, n, rows, 1);
}

TF_ROWS(probes_svguse);
