#include "test_forced_rows.h"

/* The rows of the `blobunk` document (fixture/blobunk.h): blob() over a reply of unknown bytes is a Blob whose
   size and text are that reply's unknowns, so a gate on either forks. */
static void probes_blobunk(const char *js, Probe *tab, int *n) {
    const char *ty_why = NULL; int ty_tt = 1;
    fold_row(&ty_tt, &ty_why, param_value_is(js, "/api/bu-type", "blob", "true"),
             "NOT REACHED: there is no /api/bu-type?blob=true record, so blob() over the unknown reply did not "
             "settle with a Blob");
    int slong = !!strstr(js, "\"/api/bu-size/long\""), sshort = !!strstr(js, "\"/api/bu-size/short\"");
    const char *sz_why = NULL; int sz_tt = 1;
    fold_row(&sz_tt, &sz_why, slong || sshort, "NOT REACHED: neither arm of the size gate emitted");
    fold_row(&sz_tt, &sz_why, slong && sshort,
             "only one arm of the size gate ran: the Blob's size answered as a concrete number");
    int tok = !!strstr(js, "\"/api/bu-text/ok\""), tother = !!strstr(js, "\"/api/bu-text/other\"");
    const char *tx_why = NULL; int tx_tt = 1;
    fold_row(&tx_tt, &tx_why, tok || tother, "NOT REACHED: neither arm of the text() gate emitted");
    fold_row(&tx_tt, &tx_why, tok && tother,
             "only one arm of the text() gate ran: the Blob's text answered as a concrete string");
    const Probe rows[] = {
        { "bu-type", ty_tt, "/api/bu-type", SESS_EXPLORE, ty_why },
        { "bu-size", sz_tt, "/api/bu-size/long", SESS_EXPLORE, sz_why },
        { "bu-text", tx_tt, "/api/bu-text/ok", SESS_EXPLORE, tx_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_blobunk);
