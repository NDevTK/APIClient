#include "test_forced_rows.h"

/* The rows of the `lochashpath` document (fixture/lochashpath.h): §7.2.4's hash setter keeps the members of
   this Document's address its bytes decide, so the pathname after a hash write over a reply's value has one arm,
   and after a pushed route a literal hash write keeps the pathname forking over the route. */
static void probes_lochashpath(const char *js, Probe *tab, int *n) {
    const char *p_why = NULL, *b_why = NULL; int p_tt = 1, b_tt = 1;
    fold_row(&p_tt, &p_why, !!strstr(js, "\"/api/lhpsame"),
             "NOT REACHED: there is no /api/lhpsame record, so the pathname read after the hash write never "
             "answered Chrome's `lhpsame`");
    fold_row(&p_tt, &p_why, !strstr(js, "\"/api/lhpother"),
             "there is an /api/lhpother record: after `location.hash = x` the pathname forked over the hash, "
             "a world in which the hash setter moved the path");
    fold_row(&b_tt, &b_why, !!strstr(js, "\"/api/lhpbase\"") || !!strstr(js, "\"/api/lhpbase?"),
             "NOT REACHED: there is no /api/lhpbase record, so the pathname read after the pushed route and the "
             "literal hash write never answered Chrome's `lhpbase`");
    fold_row(&b_tt, &b_why, !!strstr(js, "\"/api/lhpbaseother"),
             "there is no /api/lhpbaseother record: the literal hash write installed its destination as bytes, "
             "so the pathname stopped forking over the pushed route");
    const Probe rows[] = {
        { "lochashpath", p_tt, "/api/lhpsame", SESS_EXPLORE, p_why },
        { "lochashpath", b_tt, "/api/lhpbase", SESS_EXPLORE, b_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_lochashpath);
