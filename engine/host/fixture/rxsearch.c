#include "test_forced_rows.h"

/* The rows of the `rxsearch` document (fixture/rxsearch.h): @@search's step 9 over an unknown match is decided
   where the subject's domain decides the match, and forks into its two completions where it does not. */
static void probes_rxsearch(const char *js, Probe *tab, int *n) {
    const char *a_why = NULL, *q_why = NULL, *s_why = NULL;
    int a_tt = 1, q_tt = 1, s_tt = 1;

    fold_row(&a_tt, &a_why, !!strstr(js, "\"/api/rs-none\"") && !strstr(js, "/api/rs-some"),
             "a search for `#` over a page path and an encoded component was not -1 in every world");
    fold_row(&q_tt, &q_why, !!strstr(js, "\"/api/rs-q-none\"") && !!strstr(js, "\"/api/rs-q-some\""),
             "String.prototype.search over a page path and the raw query did not run both completions of step 9");
    fold_row(&s_tt, &s_why, !!strstr(js, "\"/api/rs-s-none\"") && !!strstr(js, "\"/api/rs-s-some\""),
             "@@search called over a page path and the raw query did not run both completions of step 9");
    const Probe rows[] = {
        { "rs-none-one-arm", a_tt, "/api/rs-none", SESS_EXPLORE, a_why },
        { "rs-string-both-arms", q_tt, "/api/rs-q-none", SESS_EXPLORE, q_why },
        { "rs-symbol-both-arms", s_tt, "/api/rs-s-none", SESS_EXPLORE, s_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_rxsearch);
