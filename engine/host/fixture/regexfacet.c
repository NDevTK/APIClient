#include "test_forced_rows.h"

/* The rows of the `regexfacet` document (fixture/regexfacet.h): each test's true arm sends a request whose `u`
   record states the test it passed. @H picks no string a pattern matches, so the arm's claim is the predicate,
   the method and pattern beside the arm it took, as a String method's test is filed (concolic_strpred_file). */
static void probes_regexfacet(const char *js, Probe *tab, int *n) {
    static const char *const url[] = { "/api/rx-digits", "/api/rx-prefix", "/api/rx-contains", "/api/rx-startswith" };
    static const char *const name[] = { "rx-digits", "rx-prefix", "rx-contains", "rx-startswith-control" };
    static const char *const pattern[] = { "^[0-9]{3,}$", "^user-", "admin", "user-" };
    Probe rows[5];

    for (int i = 0; i < 4; i++) {
        const char *why = NULL;
        int tt = 1;

        fold_row(&tt, &why, emitted_record_has(js, url[i], "\"driven\":false"),
                 "NOT REACHED: the test's true arm never sent its request");
        fold_row(&tt, &why, emitted_record_has_both(js, url[i], "\"predicates\":[", pattern[i]),
                 "the test's true arm sent a `u` whose record states no predicate naming the pattern: a RegExp "
                 "test over an unknown subject files nothing on the subject, so the arm's domain says nothing of "
                 "what the test answered");
        rows[i] = (Probe){ name[i], tt, url[i], SESS_EXPLORE, why };
    }
    {
        const char *why = NULL;
        int tt = 1;

        fold_row(&tt, &why, emitted_record_has(js, "/api/rx-global-again", "\"driven\":false"),
                 "NOT REACHED: the second test of the global regexp never answered true");
        fold_row(&tt, &why, emitted_record_has(js, "/api/rx-global-once", "\"driven\":false"),
                 "the second test of a global regexp never answered false under the first's true arm: it was "
                 "taken for the first test's question although it starts at the lastIndex that test wrote");
        rows[4] = (Probe){ "rx-global-twice", tt, "/api/rx-global-", SESS_EXPLORE, why };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_regexfacet);
