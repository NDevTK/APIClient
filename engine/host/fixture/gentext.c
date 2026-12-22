#include "test_forced_rows.h"

/* The rows of the `gentext` document (fixture/gentext.h): each group states how many values agreed with Chrome for
   Testing 159.0.8154.112. */
static void probes_gentext(const char *js, Probe *tab, int *n) {
    static const struct { const char *row, *addr, *want, *why; } R[] = {
        { "gentext-size", "/api/gentext/size", "OK7", "a generated box's text is not the item Chrome makes of it" },
        { "gentext-lines", "/api/gentext/lines", "OK6", "a generated box's text is not the item Chrome makes of it" },
        { "gentext-baseline", "/api/gentext/baseline", "OK6", "a generated box's text is not the item Chrome makes of it" },
        { "gentext-beside", "/api/gentext/beside", "OK4", "a generated box's text is not the item Chrome makes of it" },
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
        rows[i] = (Probe){ R[i].row, t, "/api/gentext/", SESS_EXPLORE, w };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_gentext);
