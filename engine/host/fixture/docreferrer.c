#include "test_forced_rows.h"

/* The row of the `docreferrer` document (fixture/docreferrer.h). */
static void probes_docreferrer(const char *js, Probe *tab, int *n) {
    static const struct { const char *param, *value, *why; } WANT[] = {
        { "frame", "https://x.test/", "NOT REACHED, or a fetched frame's document does not have its request's referrer" },
        { "none", "", "a frame under no-referrer has a referrer" },
        { "srcdoc", "https://x.test/", "a srcdoc document's referrer is not its container's origin" },
        { "about", "", "the about:blank a navigation shows has a referrer" },
        { "blank", "true", "an initial about:blank's referrer is not its creator's URL" },
        { "parsed", "", "a DOMParser document has a referrer" },
    };
    const char *why = NULL;
    int tt = 1;

    for (size_t i = 0; i < COUNTOF(WANT); i++)
        fold_row(&tt, &why, param_value_only_undriven(js, "/api/dr-done", WANT[i].param, WANT[i].value), WANT[i].why);
    const Probe rows[] = { { "document-referrer", tt, "/api/dr-done", SESS_EXPLORE, why } };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_docreferrer);
