#include "test_forced_rows.h"

/* The rows of the `slicelen` document (fixture/slicelen.h): a slice from a String's own length is empty in every
   world, and one from short of it is not decided. */
static void probes_slicelen(const char *js, Probe *tab, int *n) {
    const char *o_why = NULL, *h_why = NULL, *l_why = NULL;
    int o_tt = 1, h_tt = 1, l_tt = 1;

    fold_row(&o_tt, &o_why, !!strstr(js, "\"/api/sl-own-empty\""),
             "there is no /api/sl-own-empty record: a slice from the String's own length was not empty");
    fold_row(&o_tt, &o_why, !strstr(js, "/api/sl-own-nonempty"),
             "/api/sl-own-nonempty is in the document: `s.slice(s.length)` was answered as possibly non-empty");
    fold_row(&h_tt, &h_why, !!strstr(js, "\"/api/sl-head-empty\""),
             "there is no /api/sl-head-empty record: a slice from the unchanged replace's length was not empty");
    fold_row(&h_tt, &h_why, !strstr(js, "/api/sl-head-nonempty"),
             "/api/sl-head-nonempty is in the document: a slice from the length of the replace that returned "
             "its receiver was answered as possibly non-empty");
    fold_row(&l_tt, &l_why, !!strstr(js, "\"/api/sl-less-empty\"") && !!strstr(js, "\"/api/sl-less-nonempty\""),
             "a slice from one less than a possibly empty String's length did not run both arms");
    const Probe rows[] = {
        { "sl-own-one-arm", o_tt, "/api/sl-own-empty", SESS_EXPLORE, o_why },
        { "sl-head-one-arm", h_tt, "/api/sl-head-empty", SESS_EXPLORE, h_why },
        { "sl-less-both-arms", l_tt, "/api/sl-less-empty", SESS_EXPLORE, l_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_slicelen);
