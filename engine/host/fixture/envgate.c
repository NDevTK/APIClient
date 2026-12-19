#include "test_forced_rows.h"

/* The rows of the `envgate` document (fixture/envgate.h): both arms of each environment gate. */
static void probes_envgate(const char *js, Probe *tab, int *n) {
    const char *lg_why = NULL; int lg_tt = 1;
    fold_row(&lg_tt, &lg_why, !!strstr(js, "\"/api/eg-lang-other\""),
             "NOT REACHED: there is no /api/eg-lang-other record, so the modelled locale's own arm never ran");
    fold_row(&lg_tt, &lg_why, !!strstr(js, "\"/api/eg-lang-de\""),
             "the `de` arm of the navigator.language gate never ran: the environment value decided the branch "
             "instead of forking it");
    const char *mq_why = NULL; int mq_tt = 1;
    fold_row(&mq_tt, &mq_why, !!strstr(js, "\"/api/eg-mq-wide\""),
             "NOT REACHED: there is no /api/eg-mq-wide record, so the modelled viewport's own arm never ran");
    fold_row(&mq_tt, &mq_why, !!strstr(js, "\"/api/eg-mq-narrow\""),
             "the narrow arm of the matchMedia gate never ran: the environment value decided the branch instead "
             "of forking it");
    const Probe rows[] = {
        { "eg-lang-both", lg_tt, "/api/eg-lang-", SESS_EXPLORE, lg_why },
        { "eg-mq-both", mq_tt, "/api/eg-mq-", SESS_EXPLORE, mq_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_envgate);
