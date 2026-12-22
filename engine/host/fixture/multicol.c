#include "test_forced_rows.h"

/* The rows of the `multicol` document (fixture/multicol.h): each group states how many values agreed with Chrome for
   Testing 159.0.8154.112. */
static void probes_multicol(const char *js, Probe *tab, int *n) {
    static const struct { const char *row, *addr, *want, *why; } R[] = {
        { "multicol-count", "/api/mc/count", "OK10", "css-multicol-2's column-count" },
        { "multicol-width", "/api/mc/width", "OK8", "css-multicol-2's column-width" },
        { "multicol-height", "/api/mc/height", "OK4", "css-multicol-2's column-height" },
        { "multicol-wrap", "/api/mc/wrap", "OK4", "css-multicol-2's column-wrap" },
        { "multicol-span", "/api/mc/span", "OK3", "css-multicol-2's column-span" },
        { "multicol-fill", "/api/mc/fill", "OK3", "css-multicol-2's column-fill" },
        { "multicol-columns", "/api/mc/columns", "OK22", "css-multicol-2's columns" },
        { "multicol-context", "/api/mc/context", "10_24", "css-multicol-2 §3's independent formatting context" },
    };
    Probe rows[COUNTOF(R)];
    char quoted[64];
    unsigned i;

    for (i = 0; i < COUNTOF(R); i++) {
        const char *w = NULL;
        int t = 1;

        snprintf(quoted, sizeof quoted, "\"%s\"", R[i].addr);
        fold_row(&t, &w, !!strstr(js, quoted), "NOT REACHED: there is no record of the row's address");
        fold_row(&t, &w, param_unforced_is(js, R[i].addr, "v", R[i].want), R[i].why);
        rows[i] = (Probe){ R[i].row, t, "/api/mc/", SESS_EXPLORE, w };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_multicol);
