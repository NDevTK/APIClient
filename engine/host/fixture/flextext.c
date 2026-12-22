#include "test_forced_rows.h"

/* The rows of the `flextext` document (fixture/flextext.h): each group states how many values agreed with Chrome for
   Testing 159.0.8154.112. */
static void probes_flextext(const char *js, Probe *tab, int *n) {
    static const struct { const char *row, *addr, *want, *why; } R[] = {
        { "flextext-row", "/api/flextext/row", "OK8", "an anonymous item's text is not where Chrome puts it" },
        { "flextext-main", "/api/flextext/main", "OK4", "an anonymous item's text is not where Chrome puts it" },
        { "flextext-cross", "/api/flextext/cross", "OK10", "an anonymous item's text is not where Chrome puts it" },
        { "flextext-column", "/api/flextext/column", "OK10", "an anonymous item's text is not where Chrome puts it" },
        { "flextext-wrap", "/api/flextext/wrap", "OK3", "an anonymous item's text is not where Chrome puts it" },
        { "flextext-inline", "/api/flextext/inline", "OK3", "an anonymous item's text is not where Chrome puts it" },
    };
    Probe rows[COUNTOF(R)];
    char quoted[96];
    unsigned i;

    for (i = 0; i < COUNTOF(R); i++) {
        const char *w = NULL;
        int t = 1;

        snprintf(quoted, sizeof quoted, "\"%s\"", R[i].addr);
        fold_row(&t, &w, !!strstr(js, quoted), "NOT REACHED: there is no record of the row's address");
        /* The unforced run's request: a comparison over an environment fact forks, and its equal arm would agree
           whatever the value. */
        snprintf(quoted, sizeof quoted, "https://x.test%s?v=%s", R[i].addr, R[i].want);
        fold_row(&t, &w, tf_seen_unforced(quoted), R[i].why);
        rows[i] = (Probe){ R[i].row, t, "/api/flextext/", SESS_EXPLORE, w };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_flextext);
