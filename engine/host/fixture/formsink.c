#include "test_forced_rows.h"

/* The row of the `formsink` document (fixture/formsink.h): the document's run reaches its end past the
   submission whose action the attacker's fragment wrote. */
static void probes_formsink(const char *js, Probe *tab, int *n) {
    const char *why = NULL; int tt = 1;

    fold_row(&tt, &why, !!strstr(js, "\"/api/formsinkdone"), "NOT REACHED: there is no /api/formsinkdone record");
    const Probe rows[] = { { "formsink", tt, "/api/formsinkdone", SESS_EXPLORE, why } };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_formsink);
