#include "test_forced_rows.h"

/* The rows of the `csphop` document (fixture/csphop.h). */
static void probes_csphop(const char *js, Probe *tab, int *n) {
    static const struct { const char *param, *value, *why; } WANT[] = {
        { "fetch", "TypeError", "NOT REACHED, or a fetch was given the reply of a host its policy refuses" },
        { "xhr", "0", "an XMLHttpRequest was given that reply" },
        { "a", "error", "a script from a host its policy refuses ran" },
        { "b", "load", "a nonce did not admit its script across the redirect" },
        { "m", "error", "a redirect to an http address ran a script on an https page" },
        { "v", "connect-src|https://x.test/rr/f,connect-src|https://x.test/rr/x,script-src-elem|https://x.test/rr/a.js",
          "the violations do not name the addresses the page asked for" },
        { "p", "connect-src  'self';;  script-src 'self' 'unsafe-inline'; script-src-elem 'self' 'nonce-ok'",
          "`originalPolicy` is not the text the page wrote" },
    };
    const char *why = NULL;
    int tt = 1;

    for (size_t i = 0; i < COUNTOF(WANT); i++)
        fold_row(&tt, &why, param_value_only_undriven(js, "/api/ch-done", WANT[i].param, WANT[i].value), WANT[i].why);
    const Probe rows[] = { { "csp-subresource-redirect", tt, "/api/ch-done", SESS_EXPLORE, why } };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_csphop);
