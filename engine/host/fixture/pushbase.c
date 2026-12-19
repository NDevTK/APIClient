#include "test_forced_rows.h"

/* The row of the `pushbase` document (fixture/pushbase.h): a relative pushState over an address a hash write
   derived keeps the members that address's bytes decide, so the pathname after it has one arm. It reads
   HTML_LOCHASHPATH's record. */
static void probes_pushbase(const char *js, Probe *tab, int *n) {
    const char *v_why = NULL; int v_tt = 1;
    fold_row(&v_tt, &v_why, !!strstr(js, "\"/api/pbsame"),
             "NOT REACHED: there is no /api/pbsame record, so the pathname read after the relative pushState "
             "never answered Chrome's `pbsame`");
    fold_row(&v_tt, &v_why, !strstr(js, "\"/api/pbother"),
             "there is an /api/pbother record: the relative pushState's base was read by its shape, so the path "
             "the hash write kept was no longer decided");
    const Probe rows[] = {
        { "pushbase", v_tt, "/api/pbsame", SESS_EXPLORE, v_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_pushbase);
