#include "test_forced_rows.h"

/* The rows of the `headerlist` document (fixture/headerlist.h). */
static void probes_headerlist(const char *js, Probe *tab, int *n) {
    const char *why = NULL, *cwhy = NULL;
    int tt = 1, ct = 1;

    fold_row(&tt, &why, param_value_is(js, "/api/hdl", "joined", "9%2C%20again") && param_value_is(js, "/api/hdl", "set", "set") &&
                            param_value_is(js, "/api/hdl", "back", "back"),
             "NOT REACHED, or a name read back does not hold what was appended, set or deleted under any spelling of it");
    fold_row(&tt, &why, param_value_is(js, "/api/hdl", "has", "true") && param_value_is(js, "/api/hdl", "gone", "false"),
             "the list holds a name it was not given, or has lost one");
    fold_row(&tt, &why, param_value_is(js, "/api/hdl", "n", "302") && param_value_is(js, "/api/hdl", "order", "b%3D2a%3D1"),
             "iteration does not yield each name once in byte order, with each `set-cookie` value on its own in list order");
    /* Reads grow with the list, not with its square: the appends read none, the set and the delete one pass each, a get one
       pass, and each step of the iteration two: how many entries there are, and the entry. */
    if (tf_result_long(js, "rebuilt") == 0)   /* a path run again reads them again */
        fold_row(&ct, &cwhy, tf_result_long(js, "twHeaderReadInput") > 0 &&
                                 tf_result_long(js, "twHeaderReadInput") < 2 * 304L * 330,
                 "building the header list read its pairs again for each append");
    const Probe rows[] = { { "header-list", tt, "/api/hdl", SESS_EXPLORE, why },
                           { "header-list-reads", ct, "'X-Hl-'", SESS_EXPLORE, cwhy } };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_headerlist);
