#include "test_forced_rows.h"

/* The rows of the `recordless` document (fixture/recordless.h). */
static void probes_recordless(const char *js, Probe *tab, int *n) {
    /* Both arms of a branch on an unknown inside four recordless callees: each pair is reached only if the
       fork copied the callee's frame. */
    static const char *const arms[] = { "/api/rl/setter-a", "/api/rl/setter-b", "/api/rl/next-a", "/api/rl/next-b",
                                        "/api/rl/star-a", "/api/rl/star-b", "/api/rl/return-a", "/api/rl/return-b" };
    const char *rl_why = NULL; int rl_tt = 1;
    for (size_t i = 0; i < COUNTOF(arms); i++) {
        char q[64];
        snprintf(q, sizeof q, "\"%s\"", arms[i]);
        fold_row(&rl_tt, &rl_why, !!strstr(js, q),
                 "NOT REACHED: an arm of a branch inside a recordless callee has no record, so that fork's frame "
                 "was not copied");
    }
    const Probe rows[] = {
        { "recordless-frame-fork", rl_tt, "/api/rl/setter-a", SESS_EXPLORE, rl_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_recordless);
