#include "test_forced_rows.h"

/* The rows of the `fdunkname` document (fixture/fdunkname.h): the world with no stored member sends an empty
   FormData, and the world with one sends one entry named by the unknown key. */
static void probes_fdunkname(const char *js, Probe *tab, int *n) {
    const char *why = NULL; int tt = 1;
    fold_row(&tt, &why, !!strstr(js, "\"/api/fdunkname\""),
             "NOT REACHED: there is no /api/fdunkname record, so the document aborted appending an unknown name");
    fold_row(&tt, &why, param_value_is(js, "/api/fdunkname", "n", "0"),
             "no /api/fdunkname?n=0 record: the world where the stored record holds no member did not send");
    fold_row(&tt, &why, param_value_is(js, "/api/fdunkname", "n", "1"),
             "no /api/fdunkname?n=1 record: the world with one stored member did not iterate one entry");
    const Probe rows[] = {
        { "fdunkname", tt, "/api/fdunkname", SESS_EXPLORE, why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_fdunkname);
