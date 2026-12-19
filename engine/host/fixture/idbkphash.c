#include "test_forced_rows.h"

/* The rows of the `idbkphash` document (fixture/idbkphash.h): the same worlds as idbkpwalk's, over a key path
   whose string arm is its only one. */
static void probes_idbkphash(const char *js, Probe *tab, int *n) {
    static const struct { const char *row, *got, *why; } R[] = {
        { "idbkh-id", "7", "no /api/idbkh-put?got=7 record: no arm took the key path as the value's `id`" },
        { "idbkh-name", "nm", "no /api/idbkh-put?got=nm record: no arm took the key path as the value's `name`" },
        { "idbkh-length", "2", "no /api/idbkh-put?got=2 record: no arm took the key path as `name.length`" },
        { "idbkh-none", "DataError", "no /api/idbkh-put?got=DataError record: no arm took the key path as "
          "naming no member of the value" },
    };
    Probe rows[4];
    int i;

    for (i = 0; i < 4; i++) {
        const char *why = NULL; int tt = 1;
        fold_row(&tt, &why, param_value_is(js, "/api/idbkh-put", "got", R[i].got), R[i].why);
        rows[i] = (Probe){ R[i].row, tt, "/api/idbkh-put", SESS_EXPLORE, why };
    }
    probes_append(tab, n, rows, 4);
}

TF_ROWS(probes_idbkphash);
