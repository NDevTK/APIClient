#include "test_forced_rows.h"

/* The rows of the `pointerevents` document (fixture/pointerevents.h). */
static void probes_pointerevents(const char *js, Probe *tab, int *n) {
    static const struct { const char *row, *addr, *want, *why; } R[] = {
        { "pointerevents-box", "/api/pev/box",
          "auto:P,all:P,visible:P,fill:P,stroke:P,painted:P,bounding-box:P,none:BODY,none:BODY",
          "a value under which a box is hit is not Chrome's" },
        { "pointerevents-case", "/api/pev/case", "visiblepainted:P,visiblefill:P,visiblestroke:P",
          "a value of mixed case is not Chrome's" },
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
        rows[i] = (Probe){ R[i].row, t, "/api/pev/", SESS_EXPLORE, w };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_pointerevents);
