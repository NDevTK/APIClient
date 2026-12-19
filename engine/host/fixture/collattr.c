#include "test_forced_rows.h"

/* The rows of the `collattr` document (fixture/collattr.h): live collections filtered by an attribute answer the
   tree after a write to that attribute. */
static void probes_collattr(const char *js, Probe *tab, int *n) {
    const char *ca_why = NULL; int ca_tt = 1;
    fold_row(&ca_tt, &ca_why, !!strstr(js, "\"/api/collattr\""),
             "NOT REACHED: no /api/collattr record, so the reads of the attribute-filtered collections did not "
             "return");
    fold_row(&ca_tt, &ca_why, param_value_is(js, "/api/collattr", "c", "010") &&
                              param_value_is(js, "/api/collattr", "n", "01") &&
                              param_value_is(js, "/api/collattr", "l", "01") &&
                              param_value_is(js, "/api/collattr", "k", "01"),
             "a live collection filtered by class, name, href or id answered a length or a named key from before "
             "a write to that attribute");
    const Probe rows[] = {
        { "collection-attribute-live", ca_tt, "/api/collattr", SESS_EXPLORE, ca_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_collattr);
