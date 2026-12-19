#include "test_forced_rows.h"

/* The rows of the `globalcall` document (fixture/globalcall.h): the record a call with `window` as its this
   value returns is enumerated in both the world where it holds no member and the one where it holds one. */
static void probes_globalcall(const char *js, Probe *tab, int *n) {
    const char *why = NULL; int tt = 1;
    fold_row(&tt, &why, !!strstr(js, "\"/api/gc-keys\""),
             "NOT REACHED: there is no /api/gc-keys record, so the document aborted enumerating the call's record");
    fold_row(&tt, &why, param_value_is(js, "/api/gc-keys", "n", "0"),
             "no /api/gc-keys?n=0 record: the world where the call's record holds no member did not send");
    fold_row(&tt, &why, param_value_is(js, "/api/gc-keys", "n", "1"),
             "no /api/gc-keys?n=1 record: the call's record was not forked on its own-key set, so its identity "
             "is absent (its this value, `window`, has no name)");
    const Probe rows[] = {
        { "globalcall", tt, "/api/gc-keys", SESS_EXPLORE, why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_globalcall);
