#include "test_forced_rows.h"

/* The rows of the `onepresence` document (fixture/onepresence.h). */
static void probes_onepresence(const char *js, Probe *tab, int *n) {
    static const char *const FIRST[] = { "here", "none" }, *const SECOND[] = { "bound-truthy", "bound-falsy",
                                                                               "unbound-falsy" };
    const char *fwhy = NULL, *swhy = NULL;
    int ft = 1, st = 1, nv = 0;

    fold_row(&ft, &fwhy, param_value_is(js, "/api/onepresence/first", "v", "here") &&
                             param_value_is(js, "/api/onepresence/first", "v", "none"),
             "NOT REACHED: an arm of the property's question sent nothing");
    fold_row(&ft, &fwhy, param_values_outside(js, "/api/onepresence/first", "v", FIRST, 2, &nv) == 0,
             "the identifier threw in a world that had read the property as present");
    fold_row(&st, &swhy, param_value_is(js, "/api/onepresence/second", "v", "bound-truthy") &&
                             param_value_is(js, "/api/onepresence/second", "v", "unbound-falsy"),
             "NOT REACHED: an arm of the identifier's question sent nothing");
    fold_row(&st, &swhy, param_values_outside(js, "/api/onepresence/second", "v", SECOND, 3, &nv) == 0,
             "the property read as present in a world whose identifier had thrown");
    const Probe rows[] = { { "onepresence-property-first", ft, "/api/onepresence/first", SESS_EXPLORE, fwhy },
                           { "onepresence-identifier-first", st, "/api/onepresence/second", SESS_EXPLORE, swhy } };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_onepresence);
