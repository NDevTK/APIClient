#include "test_forced_rows.h"

/* The rows of the `rxtest` document (fixture/rxtest.h): `test` over an unknown subject is a predicate of the
   match, decided where the page's units decide the match and forked where the subject's domain allows both. */
static void probes_rxtest(const char *js, Probe *tab, int *n) {
    const char *o_why = NULL, *a_why = NULL, *e_why = NULL;
    int o_tt = 1, a_tt = 1, e_tt = 1;

    fold_row(&o_tt, &o_why, !!strstr(js, "\"/api/rt-open-yes\"") && !!strstr(js, "\"/api/rt-open-no\""),
             "`/\\?/.test` over the fragment did not run both arms: a match of unknown input was answered as a "
             "concrete Boolean");
    fold_row(&a_tt, &a_why, !!strstr(js, "\"/api/rt-anch-no\""),
             "there is no /api/rt-anch-no record: `test` over a page path the pattern cannot match was not false");
    fold_row(&a_tt, &a_why, !strstr(js, "/api/rt-anch-yes"),
             "/api/rt-anch-yes is in the document: `test` over a subject beginning `/a` matched `/^\\/\\//`");
    fold_row(&e_tt, &e_why, !!strstr(js, "\"/api/rt-exec-null\""),
             "there is no /api/rt-exec-null record: `exec` over a page path the pattern cannot match was not null");
    fold_row(&e_tt, &e_why, !strstr(js, "/api/rt-exec-match"),
             "/api/rt-exec-match is in the document: `exec` over a subject beginning `/a` matched `/^\\/\\//`");
    const Probe rows[] = {
        { "rt-open-both-arms", o_tt, "/api/rt-open-yes", SESS_EXPLORE, o_why },
        { "rt-test-one-arm", a_tt, "/api/rt-anch-no", SESS_EXPLORE, a_why },
        { "rt-exec-one-arm", e_tt, "/api/rt-exec-null", SESS_EXPLORE, e_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_rxtest);
