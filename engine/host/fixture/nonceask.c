#include "test_forced_rows.h"

/* The rows of the `nonceask` document (fixture/nonceask.h). */
static void probes_nonceask(const char *js, Probe *tab, int *n) {
    static const char *const BY[] = { "/api/nonceask-idl", "/api/nonceask-attr" };
    const char *why = NULL; int tt = 1;

    for (size_t i = 0; i < COUNTOF(BY); i++) {
        fold_row(&tt, &why, param_value_is(js, BY[i], "e", "load"),
                 "no world has the unknown nonce as the policy's: its sheet was never admitted");
        fold_row(&tt, &why, param_value_is(js, BY[i], "e", "error"),
                 "no world has the unknown nonce as another: its sheet was never refused");
    }
    const Probe rows[] = { { "nonceask", tt, "/api/nonceask-", SESS_EXPLORE, why } };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_nonceask);
