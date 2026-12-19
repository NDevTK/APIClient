#include "test_forced_rows.h"

/* The rows of the `dateparsecoerce` document (fixture/dateparsecoerce.h): Date.parse ran the page's toString
   once and parsed the date it answered. */
static void probes_dateparsecoerce(const char *js, Probe *tab, int *n) {
    const char *p_why = NULL; int p_tt = 1;
    fold_row(&p_tt, &p_why, param_value_is(js, "/api/dpc-parse", "got", "86400000-3"),
             "no /api/dpc-parse?got=86400000-3 record: Date.parse did not parse the date the page's toString "
             "answered after running it once");
    const Probe rows[] = {
        { "dpc-parse", p_tt, "/api/dpc-parse", SESS_EXPLORE, p_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_dateparsecoerce);
