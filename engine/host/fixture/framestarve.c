#include "test_forced_rows.h"

/* The rows of the `framestarve` document (fixture/framestarve.h), on the page's own run. */
static void probes_framestarve(const char *js, Probe *tab, int *n) {
    static const struct { const char *row, *param, *why; } R[] = {
        { "frame-starved-by-messages", "m", "a rendering task starved for 100 ms did not go ahead of the ready window "
                                            "messages, or an unstarved one did (HTML §8.1.7.3 step 2.1)" },
        { "frame-starved-by-timers", "t", "a rendering task starved for 100 ms did not go ahead of the ready timer "
                                          "tasks, or an unstarved one did (HTML §8.1.7.3 step 2.1)" },
    };

    for (int i = 0; i < (int)COUNTOF(R); i++) {
        const char *why = NULL;
        int tt = 1;

        fold_row(&tt, &why, !!strstr(js, "\"/api/fstarve\""), "NOT REACHED: the fifth timer made no request");
        fold_row(&tt, &why, param_unforced_is(js, "/api/fstarve", R[i].param, "0.0.0.0.1"), R[i].why);
        const Probe row[] = { { R[i].row, tt, "/api/fstarve", SESS_EXPLORE, why } };
        probes_append(tab, n, row, 1);
    }
}

TF_ROWS(probes_framestarve);
