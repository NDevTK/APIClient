#include "test_forced_rows.h"

/* The rows of the `propkeyunk` document (fixture/propkeyunk.h): an unknown key reaches both property writes
   and reads back the values written under it. */
static void probes_propkeyunk(const char *js, Probe *tab, int *n) {
    const char *why = NULL; int tt = 1;
    fold_row(&tt, &why, !!strstr(js, "\"/api/propkeyunk\""),
             "NOT REACHED: there is no /api/propkeyunk record, so the document never finished its key coercions");
    fold_row(&tt, &why, param_value_is(js, "/api/propkeyunk", "v", "1"),
             "the object literal's computed member under the unknown key did not read back as 1");
    fold_row(&tt, &why, param_value_is(js, "/api/propkeyunk", "w", "2"),
             "the compound assignment under the unknown key did not read back as 2");
    const Probe rows[] = {
        { "propkeyunk", tt, "/api/propkeyunk", SESS_EXPLORE, why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_propkeyunk);
