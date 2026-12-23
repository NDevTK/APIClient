#include "test_forced_rows.h"

/* The rows of the `transitionevents` document (fixture/transitionevents.h), one a statement of the page's. */
static void probes_transitionevents(const char *js, Probe *tab, int *n) {
    static const char *const R[][2] = {
        { "a", "run0opacity%2Ctrue%2Ctrue%2Cfalse%2Ctrue%2Ctrue%20start0opacity%2Ctrue%2Ctrue%2Cfalse%2Ctrue%2Ct"
          "rue%20end0.06opacity%2Ctrue%2Ctrue%2Cfalse%2Ctrue%2Ctrue" },
        { "b", "run0%20start0%20end0.06" },
        { "c", "run0.02%20start0.02%20end0.06" },
        { "d", "end0.04width%20end0.06opacity%20run0opacity%20run0width%20start0opacity%20start0width" },
        { "e", "run0%20start0%20cancel" },
        { "f", "run%20start%20cancel%20run%20start%20end" },
        { "g", "object%20run0%20start0%20end0.06%20idltransitionend" },
    };
    static char name[COUNTOF(R)][24], addr[COUNTOF(R)][24];
    Probe rows[COUNTOF(R)];

    for (size_t i = 0; i < COUNTOF(R); i++) {
        const char *w = NULL;
        int t = 1;

        snprintf(name[i], sizeof name[i], "transition-events-%s", R[i][0]);
        snprintf(addr[i], sizeof addr[i], "/api/tev/%s", R[i][0]);
        fold_row(&t, &w, param_value_only_undriven(js, addr[i], "v", R[i][1]), "a transition's events are not Chrome's");
        rows[i] = (Probe){ name[i], t, "/api/tev/", SESS_EXPLORE, w };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_transitionevents);
