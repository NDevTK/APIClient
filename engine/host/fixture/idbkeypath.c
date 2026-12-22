#include "test_forced_rows.h"

/* The rows of the `idbkeypath` document (fixture/idbkeypath.h): key paths read from a JSON reply run §2.5's
   valid world and its SyntaxError world at createObjectStore and createIndex, and §4.4 step 8's
   InvalidAccessError world beside the created store under autoIncrement. */
static void probes_idbkeypath(const char *js, Probe *tab, int *n) {
    static const struct { const char *row, *url, *got, *why; } R[] = {
        { "idbkp-store-ok", "/api/idbkp-store", "ok", "no /api/idbkp-store?got=ok record: no arm created the "
          "store with the reply's key path as a valid one" },
        { "idbkp-store-syntax", "/api/idbkp-store", "SyntaxError", "no /api/idbkp-store?got=SyntaxError record: "
          "no arm took the reply's key path as one §2.5 refuses" },
        { "idbkp-index-ok", "/api/idbkp-index", "ok", "no /api/idbkp-index?got=ok record: no arm created the "
          "index with the reply's key path as a valid one" },
        { "idbkp-index-syntax", "/api/idbkp-index", "SyntaxError", "no /api/idbkp-index?got=SyntaxError record: "
          "no arm took the reply's index key path as one §2.5 refuses" },
        { "idbkp-auto-ok", "/api/idbkp-auto", "ok", "no /api/idbkp-auto?got=ok record: no arm created the "
          "autoIncrement store over a non-empty key path" },
        { "idbkp-auto-access", "/api/idbkp-auto", "InvalidAccessError", "no /api/idbkp-auto?got="
          "InvalidAccessError record: no arm took the autoIncrement key path as empty or a sequence" },
    };
    Probe rows[6];
    int i;

    for (i = 0; i < 6; i++) {
        const char *why = NULL; int tt = 1;
        fold_row(&tt, &why, param_env_arm_is(js, R[i].url, "got", R[i].got), R[i].why);
        rows[i] = (Probe){ R[i].row, tt, R[i].url, SESS_EXPLORE, why };
    }
    probes_append(tab, n, rows, 6);
}

TF_ROWS(probes_idbkeypath);
