#include "test_forced_rows.h"

/* The rows of the `uirfork` document (fixture/uirfork.h). */
static void probes_uirfork(const char *js, Probe *tab, int *n) {
    static const struct { const char *url, *param, *value, *why; } WANT[] = {
        { "/api/uf-done-plain", "fetch", "TypeError", "NOT REACHED, or an http fetch of the https page was answered" },
        { "/api/uf-done-plain", "xhr", "0", "an http XMLHttpRequest of the https page was answered" },
        { "/api/uf-done-plain", "ws", "SecurityError", "a ws: socket of the https page did not throw" },
        { "/api/uf-done-plain", "frame", "about:blank", "an http frame of the https page loaded" },
        { "/api/uf-done-up", "fetch", "ok", "the policy did not upgrade a fetch" },
        { "/api/uf-done-up", "xhr", "200https://other.test/uf-x", "the policy did not upgrade an XMLHttpRequest" },
        { "/api/uf-done-up", "ws", "wss://other.test/uf-s", "the policy did not upgrade a socket" },
        { "/api/uf-done-up", "frame", "https://x.test/uf-frame.html", "the policy did not upgrade a frame" },
    };
    const char *why = NULL;
    int tt = 1;

    for (size_t i = 0; i < COUNTOF(WANT); i++)
        fold_row(&tt, &why, param_value_only_undriven(js, WANT[i].url, WANT[i].param, WANT[i].value), WANT[i].why);
    const Probe rows[] = { { "upgrade-insecure-per-path", tt, "/api/uf-done-", SESS_EXPLORE, why } };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_uirfork);
