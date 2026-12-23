#include "test_forced_rows.h"

/* The rows of the `xhrsink` document (fixture/xhrsink.h). */
static void probes_xhrsink(const char *js, Probe *tab, int *n) {
    static const struct { const char *src, *row, *key; } SENT[] = {
        { "[a]", "xk-async-fired", "xkA" }, { "[s]", "xk-sync-fired", "xkS" },
    };
    Probe rows[COUNTOF(SENT)];
    char src[256];

    for (size_t i = 0; i < COUNTOF(SENT); i++) {
        const char *why = NULL;
        int ok = 1;

        fold_row(&ok, &why, s_rooted_source(js, "request", SENT[i].src, src, sizeof src),
                 "NOT REACHED: no request search is rooted in the query value open() was given");
        fold_row(&ok, &why, src[0] && s_stage(js, "request", src) == S_FIRED,
                 "the request was not seen leaving for the attacker's host");
        rows[i] = (Probe){ SENT[i].row, ok, SENT[i].key, SESS_EXPLORE, why };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_xhrsink);
