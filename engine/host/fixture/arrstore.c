#include "test_forced_rows.h"

/* The row of an array-storage document (fixture/arrstore.h) reporting at `url`, both static strings. */
static void arrstore_rows(const char *js, Probe *tab, int *n, const char *url, const char *name) {
    static const char *const ok[5][2] = { { "1.0.1.2.3", "0.1.2.3" }, { "1.2.3.0.1.2.3", ".2.3.0.1.2.3" },
                                          { "1.0.1.2.3", "1.....6.0.1.2.3" }, { "1.2.3.0.1.2.3", "0.1.2.3" },
                                          { "1.2.0.1.2.3", "9.2.0.1.2.3" } };
    static const char *const pn[5] = { "a", "b", "c", "d", "e" };
    const char *why = NULL;
    int tt = 1, nv, outside = 0;
    Probe rows[1];

    for (int i = 0; i < 5; i++) outside += param_values_outside(js, url, pn[i], ok[i], 2, &nv);
    fold_row(&tt, &why, param_env_arm_is(js, url, "a", ok[0][0]) && param_env_arm_is(js, url, "a", ok[0][1]),
             "NOT REACHED: the two worlds did not both report their arrays");
    fold_row(&tt, &why, outside == 0, "a world's array holds what its own writes did not make");
    rows[0] = (Probe){ name, tt, url, SESS_EXPLORE, why };
    probes_append(tab, n, rows, 1);
}

static void probes_arrstore(const char *js, Probe *tab, int *n) {
    arrstore_rows(js, tab, n, "/api/arrstore-k", "arrstore");
}

TF_ROWS(probes_arrstore);

/* The row of the `arrstoresale` document: arrstore's at the smallest RAM share. */
static void probes_arrstoresale(const char *js, Probe *tab, int *n) {
    arrstore_rows(js, tab, n, "/api/arrstoresale-k", "arrstoresale");
}

TF_ROWS(probes_arrstoresale);
