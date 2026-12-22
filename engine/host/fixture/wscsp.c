#include "test_forced_rows.h"

/* The rows of the `wscsp` document (fixture/wscsp.h). */
static void probes_wscsp(const char *js, Probe *tab, int *n) {
    const char *why = NULL;
    int tt = 1;

    fold_row(&tt, &why, param_value_only_undriven(js, "/api/wc-done", "log", "wss://other.test/s:3,error3"),
             "NOT REACHED, or the refused socket was not constructed CLOSED to fire `error` alone");
    fold_row(&tt, &why, param_value_only_undriven(js, "/api/wc-done", "e", "SecurityError18"),
             "an insecure socket on an https page did not throw");
    fold_row(&tt, &why, param_value_only_undriven(js, "/api/wc-done", "v", "connect-src|wss://other.test/s"),
             "the violation does not name the socket's own URL");
    const Probe rows[] = { { "websocket-csp", tt, "/api/wc-done", SESS_EXPLORE, why } };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_wscsp);
