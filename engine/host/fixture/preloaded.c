#include "test_forced_rows.h"

/* The rows of the `preloaded` document (fixture/preloaded.h). */
static void probes_preloaded(const char *js, Probe *tab, int *n) {
    static const struct { const char *url, *type; } ASKED[] = {
        { "/api/preloaded-script", "error" }, { "/api/preloaded-style", "error" }, { "/api/preloaded-fetch", "load" },
        { "/api/preloaded-image", "load" }, { "/api/preloaded-text", "error" },
    };
    const char *why = NULL, *fwhy = NULL; int tt = 1, ft = 1;

    for (size_t i = 0; i < COUNTOF(ASKED); i++)
        fold_value_only(&tt, &why, js, ASKED[i].url, "e", ASKED[i].type,
                        "a preload fired the other event, or none");
    fold_row(&ft, &fwhy, param_value_is(js, "/api/preloaded-fork", "e", "error"),
             "the arm that preloads a script takes a 404 for a load");
    fold_row(&ft, &fwhy, param_value_is(js, "/api/preloaded-fork", "e", "load"),
             "the arm that preloads a fetch takes a 404 for an error");
    const Probe rows[] = { { "preloaded-event", tt, "/api/preloaded-", SESS_EXPLORE, why },
                           { "preloaded-fork", ft, "/pl/fork", SESS_EXPLORE, fwhy } };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_preloaded);
