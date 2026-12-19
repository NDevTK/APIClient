#include "test_forced_rows.h"

/* The rows of the `mixedroot` document (fixture/mixedroot.h): a value an environment unknown's identity names
   reaches the markup sink alone and joined with application state, and the joined write is searched at the
   member that declares (document.cookie) rather than at the environment unknown. */
static void probes_mixedroot(const char *js, Probe *tab, int *n) {
    const char *mj_why = NULL; int mj_tt = 1;
    fold_row(&mj_tt, &mj_why, !!strstr(js, "\"/api/mr-alone\"") && !!strstr(js, "\"/api/mr-joined\""),
             "NOT REACHED: there is no /api/mr-alone or /api/mr-joined record, so the run did not pass both writes");
    const char *mj_key;
    fold_row(&mj_tt, &mj_why, s_entry(js, NULL, "innerHTML", "document.cookie", 1, &mj_key) != NULL,
             "no innerHTML @S record is searched at document.cookie: the joined write's value carries the "
             "environment unknown's identity, and a search keyed by that identity injects where no party "
             "writes, while the member that declares application state is never searched");
    const Probe rows[] = {
        { "mr-member-search", mj_tt, "var mrTag", SESS_EXPLORE, mj_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_mixedroot);
