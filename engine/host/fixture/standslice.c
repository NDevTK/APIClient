#include "test_forced_rows.h"

/* The row of the `standslice` document (fixture/standslice.h): its checkpoint ran to its last job. Its stand
   series is compared across slice budgets by engine/build.mjs's slicing parity stage, not here. */
static void probes_standslice(const char *js, Probe *tab, int *n) {
    const TfErrEdges *end = tf_err_edges("ssBOOMssEND");
    const char *why = NULL; int tt = 1;

    (void)js;
    fold_row(&tt, &why, end && end->stands > 0,
             "NOT REACHED: the stream did not announce `ssBOOMssEND`, so the checkpoint's last job never ran");
    const Probe rows[] = {
        { "standslice-ran", tt, "ssBOOMssEND", SESS_EXPLORE, why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_standslice);
