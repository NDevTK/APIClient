#include "test_forced_rows.h"

/* The rows of the `parsenum` document (fixture/parsenum.h), at the fixture display's 1280 CSS px. */
static void probes_parsenum(const char *js, Probe *tab, int *n) {
    static const struct { const char *row, *addr, *key, *want, *why; } R[] = {
        { "parsenum-int", "/api/parsenum/value", "i", "1280", "parseInt over an unknown lost its example" },
        { "parsenum-float", "/api/parsenum/value", "f", "1280.5", "parseFloat over an unknown lost its example" },
        { "parsenum-radix", "/api/parsenum/value", "x", "4736", "parseInt's radix over an unknown was not read" },
        { "parsenum-own", "/api/parsenum/own", "v", "1280", "the unknown an object's toString answers lost its example" },
        { "parsenum-arms", "/api/parsenum/arms", "v", "100", "one parse's branch decided another parse's" },
    };
    Probe rows[COUNTOF(R)];
    unsigned i;

    for (i = 0; i < COUNTOF(R); i++) {
        const char *w = NULL;
        int t = 1;

        fold_row(&t, &w, param_unforced_is(js, R[i].addr, R[i].key, R[i].want), R[i].why);
        rows[i] = (Probe){ R[i].row, t, "/api/parsenum/", SESS_EXPLORE, w };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_parsenum);
