#include "test_forced_rows.h"

/* The rows of the `idbkpwalk` document (fixture/idbkpwalk.h): a put into a store whose key path is unknown runs
   one world per member of the value the key path can name, and the world where it names none. */
static void probes_idbkpwalk(const char *js, Probe *tab, int *n) {
    static const struct { const char *row, *got, *why; } R[] = {
        { "idbkw-id", "7", "no /api/idbkw-put?got=7 record: no arm took the key path as the value's `id`" },
        { "idbkw-name", "nm", "no /api/idbkw-put?got=nm record: no arm took the key path as the value's `name`" },
        { "idbkw-length", "2", "no /api/idbkw-put?got=2 record: no arm took the key path as `name.length`" },
        { "idbkw-none", "DataError", "no /api/idbkw-put?got=DataError record: no arm took the key path as "
          "naming no member of the value" },
    };
    Probe rows[4];
    int i;

    for (i = 0; i < 4; i++) {
        const char *why = NULL; int tt = 1;
        fold_row(&tt, &why, param_env_arm_is(js, "/api/idbkw-put", "got", R[i].got), R[i].why);
        rows[i] = (Probe){ R[i].row, tt, "/api/idbkw-put", SESS_EXPLORE, why };
    }
    probes_append(tab, n, rows, 4);
}

TF_ROWS(probes_idbkpwalk);
