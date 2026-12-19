#include "test_forced_rows.h"

/* The rows of the `strsearch` document (fixture/strsearch.h): a replace with a String searchValue keeps the
   receiver's units no occurrence can reach, so a page-written path's host stays the document's. */
static void probes_strsearch(const char *js, Probe *tab, int *n) {
    const char *a_why = NULL, *b_why = NULL, *o_why = NULL;
    int a_tt = 1, b_tt = 1, o_tt = 1;

    fold_row(&a_tt, &a_why, !!strstr(js, "\"/api/ss-none-same\"") && !strstr(js, "/api/ss-none-cross"),
             "a replace of `#` over a page path and an encoded component did not keep the path's host: no "
             "occurrence is possible, so every world returns the receiver");
    fold_row(&b_tt, &b_why, !!strstr(js, "\"/api/ss-tail-same\"") && !strstr(js, "/api/ss-tail-cross"),
             "a replace of `#` over a page path and the raw query did not keep the path's host: an occurrence "
             "can only begin after the path");
    fold_row(&o_tt, &o_why, !!strstr(js, "\"/api/ss-open-same\"") && !!strstr(js, "\"/api/ss-open-cross\""),
             "the replaced fragment did not run both arms: a host the attacker picks was answered as concrete");
    const Probe rows[] = {
        { "ss-none-one-arm", a_tt, "/api/ss-none-same", SESS_EXPLORE, a_why },
        { "ss-tail-one-arm", b_tt, "/api/ss-tail-same", SESS_EXPLORE, b_why },
        { "ss-open-both-arms", o_tt, "/api/ss-open-same", SESS_EXPLORE, o_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_strsearch);
