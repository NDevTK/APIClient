#include "test_forced_rows.h"

/* The rows of the `fontvariant` document (fixture/fontvariant.h): each group states how many values agreed with Chrome
   for Testing 159.0.8154.112, and the two arms of the fork state the shorthand each declared. */
static void probes_fontvariant(const char *js, Probe *tab, int *n) {
    static const struct { const char *row, *addr, *want, *why; } R[] = {
        { "font-variant-ligatures", "/api/fv/ligatures", "OK7", "css-fonts-4 §6.4's font-variant-ligatures" },
        { "font-variant-caps", "/api/fv/caps", "OK9", "css-fonts-4 §6.6's font-variant-caps" },
        { "font-variant-numeric", "/api/fv/numeric", "OK7", "css-fonts-4 §6.7's font-variant-numeric" },
        { "font-variant-east-asian", "/api/fv/eastasian", "OK6", "css-fonts-4 §6.10's font-variant-east-asian" },
        { "font-variant-alternates", "/api/fv/alternates", "OK11", "css-fonts-4 §6.8's font-variant-alternates" },
        { "font-variant-position", "/api/fv/position", "OK4", "css-fonts-4 §6.5's font-variant-position" },
        { "font-variant-emoji", "/api/fv/emoji", "OK5", "css-fonts-4 §9.3's font-variant-emoji" },
        { "font-variant-shorthand", "/api/fv/shorthand", "OK18", "css-fonts-4 §6.11's font-variant" },
        { "font-variant-width", "/api/fv/width", "OK20", "the features and synthesized capitals a text measures with" },
        { "font-family-names", "/api/fv/family", "OK8", "css-fonts-4 §2.1.1's names of several identifiers" },
        { "font-variant-fork-none", "/api/fvFork/none", "none", "the shorthand's `none` under the fork's first arm" },
        { "font-variant-fork-sub", "/api/fvFork/normal", "sub", "the shorthand's `sub` under the fork's second arm" },
    };
    Probe rows[COUNTOF(R)];
    char quoted[64];
    unsigned i;

    for (i = 0; i < COUNTOF(R); i++) {
        const char *w = NULL;
        int t = 1;

        snprintf(quoted, sizeof quoted, "\"%s\"", R[i].addr);
        fold_row(&t, &w, !!strstr(js, quoted), "NOT REACHED: there is no record of the row's address");
        /* A row of the fork is an arm's own. */
        fold_row(&t, &w, strstr(R[i].addr, "/api/fvFork/") ? param_value_is(js, R[i].addr, "v", R[i].want)
                         : param_unforced_is(js, R[i].addr, "v", R[i].want), R[i].why);
        rows[i] = (Probe){ R[i].row, t, i < 8 ? "/api/fv/" : i < 10 ? R[i].addr : "/api/fvFork/", SESS_EXPLORE, w };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_fontvariant);
