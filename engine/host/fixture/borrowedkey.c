#include "test_forced_rows.h"

/* The rows of the `borrowedkey` document (fixture/borrowedkey.h). */
static void probes_borrowedkey(const char *js, Probe *tab, int *n) {
    /* An object spread copies a property whose value is its own key's string, under a borrowed key. */
    const char *bk_why = NULL; int bk_tt = 1;
    fold_row(&bk_tt, &bk_why, !!strstr(js, "\"/api/borrowedkey\""),
             "NOT REACHED: there is no /api/borrowedkey record at all, so the spread did not complete");
    fold_row(&bk_tt, &bk_why, param_value_is(js, "/api/borrowedkey", "v", "shared"),
             "ECMAScript §7.3.25 CopyDataProperties ( target, source, excludedItems ): the copy's `shared` "
             "property does not hold the source's value");
    const Probe rows[] = {
        { "borrowed-key-value", bk_tt, "/api/borrowedkey", SESS_EXPLORE, bk_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_borrowedkey);
