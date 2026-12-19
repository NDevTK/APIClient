#include "test_forced_rows.h"

/* The rows of the `agendefer` document (fixture/agendefer.h). */
static void probes_agendefer(const char *js, Probe *tab, int *n) {
    /* Both arms of a branch in page code an async generator's queue runs while its drive is deferred, each read
       at the settle the deferred drive delivers in that arm's world. */
    static const char *const arms[] = { "/api/ad/ret-a", "/api/ad/ret-b", "/api/ad/body-a", "/api/ad/body-b",
                                        "/api/ad/step-a", "/api/ad/step-b" };
    const char *ad_why = NULL; int ad_tt = 1;
    for (size_t i = 0; i < COUNTOF(arms); i++) {
        char q[64];
        snprintf(q, sizeof q, "\"%s\"", arms[i]);
        fold_row(&ad_tt, &ad_why, !!strstr(js, q),
                 "NOT REACHED: an arm forked while an async generator's drive was deferred has no record, so that "
                 "fork's deferred drive was not copied");
    }
    const Probe rows[] = {
        { "agen-defer-fork", ad_tt, "__tfAgenDeferRole", SESS_EXPLORE, ad_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_agendefer);
