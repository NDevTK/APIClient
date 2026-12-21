#include "test_forced_rows.h"

/* The row of the `csident` document (fixture/csident.h): the script's own two values answer Chrome's csone and cstwo
   and no other world, since an arm against a value this path wrote is contradicted; the HTTP-stored value answers
   Chrome's arm and its other one, through CookieStore and through document.cookie alike. */
static void probes_csident(const char *js, Probe *tab, int *n) {
    const char *why = NULL; int tt = 1;
    fold_row(&tt, &why, !!strstr(js, "\"/api/csident\"") && !!strstr(js, "\"/api/csdoc\""),
             "NOT REACHED: there is no /api/csident or no /api/csdoc record, so getAll over the stored cookies aborted "
             "or never settled, or the document.cookie read threw");
    fold_row(&tt, &why, !!strstr(js, "\"csone\"") && !!strstr(js, "\"cstwo\"") && !!strstr(js, "\"cshthree\"") &&
                            !!strstr(js, "\"docthree\""),
             "the records do not carry Chrome's csone, cstwo, cshthree and docthree: a cookie's value did not answer "
             "its own observed example");
    fold_row(&tt, &why, !strstr(js, "\"csother\""),
             "a csother world: a branch over a value this path's own script stored took the arm its write contradicts");
    fold_row(&tt, &why, !!strstr(js, "\"cshother\"") && !!strstr(js, "\"docother\""),
             "no cshother or no docother world: a value an HTTP API stored is not application state the page's branch "
             "forks over, so an app gate over a server's cookie hides its other arm");
    const Probe rows[] = { { "csident", tt, "'csa=1'", SESS_EXPLORE, why } };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_csident);
