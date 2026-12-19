#include "test_forced_rows.h"

/* The rows of the four collenum documents (fixture/collenum.h): the internal methods of a live collection that a
   builtin reaches answer the collection's indices and its expandos. */
static void probes_collenum(const char *js, Probe *tab, int *n) {
    const char *fi_why = NULL, *ky_why = NULL, *ho_why = NULL, *ex_why = NULL;
    int fi_tt = 1, ky_tt = 1, ho_tt = 1, ex_tt = 1;
    fold_row(&fi_tt, &fi_why, param_value_is(js, "/api/collforin", "k", "0-1-2"),
             "a for-in over a three-element `children` did not list the indices 0, 1 and 2");
    fold_row(&ky_tt, &ky_why, param_value_is(js, "/api/collkeys", "k", "0-1-2") &&
                              param_value_is(js, "/api/collkeys", "n", "0-1-2"),
             "Object.keys and Object.getOwnPropertyNames of a three-element `children` did not answer 0, 1, 2");
    fold_row(&ho_tt, &ho_why, param_value_is(js, "/api/collhasown", "h", "10"),
             "hasOwnProperty over a fresh three-element collection did not answer true for 1 and false for 5");
    fold_row(&ex_tt, &ex_why, param_value_is(js, "/api/collexpando", "e", "5") &&
                              param_value_is(js, "/api/collexpando", "l", "3"),
             "an expando written on an HTMLCollection did not read back, or its length moved");
    const Probe rows[] = {
        { "collection-for-in", fi_tt, "/api/collforin", SESS_EXPLORE, fi_why },
        { "collection-own-keys", ky_tt, "/api/collkeys", SESS_EXPLORE, ky_why },
        { "collection-has-own", ho_tt, "/api/collhasown", SESS_EXPLORE, ho_why },
        { "collection-expando-set", ex_tt, "/api/collexpando", SESS_EXPLORE, ex_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_collenum);
