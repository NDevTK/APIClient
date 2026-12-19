#include "test_forced_rows.h"

/* The rows of the `collrest` document (fixture/collrest.h): live collections over 50,001 elements answer their
   length, an index, item(), namedItem() and a named key. */
static void probes_collrest(const char *js, Probe *tab, int *n) {
    const char *cr_why = NULL; int cr_tt = 1;
    fold_row(&cr_tt, &cr_why, !!strstr(js, "\"/api/collrest\""),
             "NOT REACHED: no /api/collrest record, so the reads of the long collections did not all return");
    fold_row(&cr_tt, &cr_why, param_value_is(js, "/api/collrest", "n", "50001") &&
                              param_value_is(js, "/api/collrest", "l", "crLast") &&
                              param_value_is(js, "/api/collrest", "m", "1") &&
                              param_value_is(js, "/api/collrest", "k", "11") &&
                              param_value_is(js, "/api/collrest", "c", "50001"),
             "the long collections do not read back as 50001 members whose last is crLast, through the index, "
             "item(), namedItem(), the named key, children and childNodes");
    const Probe rows[] = {
        { "collection-walk-rest", cr_tt, "/api/collrest", SESS_EXPLORE, cr_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_collrest);
