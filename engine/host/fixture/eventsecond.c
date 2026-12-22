#include "test_forced_rows.h"

/* The rows of the `eventsecond` document (fixture/eventsecond.h). */
static void probes_eventsecond(const char *js, Probe *tab, int *n) {
    static const struct { const char *row, *at, *param, *want, *why; } R[] = {
        { "eventsecond-legacy", "/api/es/legacy", "t", "webkitAnimationEnd",
          "DOM §2.9 invoke step 11: the second pass did not give the event its legacy type" },
        { "eventsecond-both", "/api/es/both", "l", "s",
          "DOM §2.9 invoke step 11: an element with an animationend listener got the legacy pass too" },
        { "eventsecond-inline", "/api/es/inline", "l", "SyntaxError.SyntaxError.",
          "HTML §8.1.8.1: an inline handler that does not parse was not reported once and made null" },
        { "eventsecond-idb", "/api/es/idb", "l", "c1Re.r2Re.t3Re.d3Re.t2Tr.d3Tr",
          "Indexed Database §2.7 and §2.8: a request's error or a transaction's abort did not reach the connection" },
    };

    for (int i = 0; i < (int)COUNTOF(R); i++) {
        const char *why = NULL; int tt = 1;
        fold_row(&tt, &why, strstr(js, R[i].at) != NULL, "NOT REACHED: the request that states this row's value was not made");
        fold_row(&tt, &why, param_value_only_undriven(js, R[i].at, R[i].param, R[i].want), R[i].why);
        const Probe row[] = { { R[i].row, tt, R[i].at, SESS_EXPLORE, why } };
        probes_append(tab, n, row, 1);
    }

    const char *why = NULL; int tt = 1;
    FORK_ROW(js, &tt, &why, "/api/es/world", "h", "the connection's error handler", "kept_firstRe", "set_second3");
    fold_row(&tt, &why, param_value_count_of(js, "/api/es/world", "h", "kept_second3") == 0 &&
                        param_value_count_of(js, "/api/es/world", "h", "set_firstRe") == 0,
             "the request's error ran the handler the other world set");
    const Probe world[] = { { "eventsecond-world", tt, "/api/es/world", SESS_EXPLORE, why } };
    probes_append(tab, n, world, 1);
}

TF_ROWS(probes_eventsecond);
