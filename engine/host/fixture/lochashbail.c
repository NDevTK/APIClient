#include "test_forced_rows.h"

/* The row of the `lochashbail` document (fixture/lochashbail.h): HTML §7.2.4's hash setter step 8 over a reply's
   value is a question over the reply, so the observed run navigates as Chrome does with {"hash":"h"} and a
   world where the computed fragment equals the address's bails out as Chrome does with {"hash":""}. */
static void probes_lochashbail(const char *js, Probe *tab, int *n) {
    const char *why = NULL; int tt = 1;
    fold_row(&tt, &why, !!strstr(js, "\"/api/lhbmoved"),
             "NOT REACHED: there is no /api/lhbmoved record, so `location.hash = u.hash` over Chrome's reply did "
             "not navigate");
    fold_row(&tt, &why, !!strstr(js, "\"/api/lhbbail"),
             "there is no /api/lhbbail record: §7.2.4's step 8 bailout was decided by the reply's example, so no "
             "world kept the address where the computed fragment equals it");
    const Probe rows[] = { { "lochashbail", tt, "/api/lhbrec", SESS_EXPLORE, why } };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_lochashbail);
