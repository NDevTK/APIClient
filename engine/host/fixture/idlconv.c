#include "test_forced_rows.h"

/* The rows of the `idlconv` document (fixture/idlconv.h). */
static void probes_idlconv(const char *js, Probe *tab, int *n) {
    static const struct { const char *row, *at, *want, *why; } R[] = {
        { "idlconv-callback", "/api/ic-callback", "TypeError%2CTypeError%2CTypeError%2CTypeError%2CTypeError",
          "Web IDL §3.2.19: a required callback did not refuse a value that is not callable" },
    };

    for (int i = 0; i < (int)COUNTOF(R); i++) {
        const char *why = NULL; int tt = 1;
        fold_row(&tt, &why, strstr(js, R[i].at) != NULL, "NOT REACHED: the request that states this row's value was not made");
        fold_row(&tt, &why, param_value_only_undriven(js, R[i].at, "v", R[i].want), R[i].why);
        const Probe row[] = { { R[i].row, tt, R[i].at, SESS_EXPLORE, why } };
        probes_append(tab, n, row, 1);
    }
}

TF_ROWS(probes_idlconv);
