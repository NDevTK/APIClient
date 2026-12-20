#include "test_forced_rows.h"

/* The row of the `unkopen` document (fixture/unkopen.h): window.open given a reply member its forced arm holds no
   example of runs past the call, and the observed run takes the arm the reply's example gives. */
static void probes_unkopen(const char *js, Probe *tab, int *n) {
    const char *why = NULL; int tt = 1;

    fold_row(&tt, &why, !!strstr(js, "\"/api/uaopenobserved"), "NOT REACHED: the observed run's request is missing");
    fold_row(&tt, &why, !!strstr(js, "\"/api/uaopenforced"),
             "there is no /api/uaopenforced record: window.open's url held no example on the forced arm and the "
             "world ended in the call");
    const Probe rows[] = { { "unkopen", tt, "/api/uaopenforced", SESS_EXPLORE, why } };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_unkopen);
