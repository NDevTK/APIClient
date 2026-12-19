#include "test_forced_rows.h"

/* The rows of the `timegate` document (fixture/timegate.h): both arms of each gate. A row whose arms differ
   between two runs of one binary is the host's sample deciding, which only a fork removes. */
static void probes_timegate(const char *js, Probe *tab, int *n) {
    int sampled = !!strstr(js, "\"/api/tg-sampled\""), unsampled = !!strstr(js, "\"/api/tg-unsampled\"");
    int night = !!strstr(js, "\"/api/tg-night\""), day = !!strstr(js, "\"/api/tg-day\"");
    const char *rn_why = NULL; int rn_tt = 1;
    fold_row(&rn_tt, &rn_why, sampled || unsampled,
             "NOT REACHED: neither arm of the Math.random() gate emitted, so the script never ran");
    fold_row(&rn_tt, &rn_why, sampled && unsampled,
             "only one arm of the Math.random() gate ran: the host's sample decided the branch instead of forking it");
    const char *ck_why = NULL; int ck_tt = 1;
    fold_row(&ck_tt, &ck_why, night || day,
             "NOT REACHED: neither arm of the clock gate emitted, so the script never ran");
    fold_row(&ck_tt, &ck_why, night && day,
             "only one arm of the clock gate ran: the host's clock decided the branch instead of forking it");
    const Probe rows[] = {
        { "tg-random-both", rn_tt, "/api/tg-sampled", SESS_EXPLORE, rn_why },
        { "tg-clock-both", ck_tt, "/api/tg-night", SESS_EXPLORE, ck_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_timegate);
