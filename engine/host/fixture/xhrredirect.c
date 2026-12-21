#include "test_forced_rows.h"

/* The rows of the `xhrredirect` document (fixture/xhrredirect.h). */
static void probes_xhrredirect(const char *js, Probe *tab, int *n) {
    static const struct { const char *row, *at, *param, *want, *why; } R[] = {
        { "xhrredirect-url", "/api/xr-url", "u", "https%3A%2F%2Fx.test%2Fmoved%2Fdeep%2Fxrchunk.js",
          "XHR §3.6.1: responseURL after a redirect is not the last of the reply's URL list" },
        { "xhrredirect-base", "/api/xr-dep", "v", "deep",
          "HTML §8.1.4.1: the redirected chunk's relative import did not resolve against the response's URL" },
        { "xhrredirect-charset", "/api/xr-doc", "c", "windows-1252",
          "XHR §3.6.6: the response document's encoding is not its Content-Type's charset" },
        { "xhrredirect-text", "/api/xr-doc", "n", "4",
          "XHR §3.6.6: the response document's bytes were not decoded with its charset (`caf\\xe9` is 4 characters)" },
    };

    for (int i = 0; i < (int)COUNTOF(R); i++) {
        const char *why = NULL; int tt = 1;
        fold_row(&tt, &why, strstr(js, R[i].at) != NULL, "NOT REACHED: the request that states this row's value was not made");
        fold_row(&tt, &why, param_value_only_undriven(js, R[i].at, R[i].param, R[i].want), R[i].why);
        const Probe row[] = { { R[i].row, tt, R[i].at, SESS_EXPLORE, why } };
        probes_append(tab, n, row, 1);
    }
}

TF_ROWS(probes_xhrredirect);
