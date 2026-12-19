#include "test_forced_rows.h"

/* The rows of the `forkkey` document (fixture/forkkey.h). */
static void probes_forkkey(const char *js, Probe *tab, int *n) {
    /* The arm that consumed 40 times is reached, and the result document stays small: an identity derived from
       itself 40 times is bounded rather than spelled. */
    const char *fk_why = NULL; int fk_tt = 1;
    fold_row(&fk_tt, &fk_why, !!strstr(js, "\"/api/forkkey\""),
             "NOT REACHED: there is no /api/forkkey record at all");
    fold_row(&fk_tt, &fk_why, param_value_is(js, "/api/forkkey", "n", "40"),
             "no arm consumed the source 40 times");
    fold_row(&fk_tt, &fk_why, strlen(js) < ((size_t)1 << 20),
             "the result document grew past 1 MiB: an identity is spelling its derivation, which doubles with "
             "each iteration of the loop");
    const Probe rows[] = {
        { "self-derived-identity-bounded", fk_tt, "/api/forkkey", SESS_EXPLORE, fk_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_forkkey);
