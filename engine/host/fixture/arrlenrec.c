#include "test_forced_rows.h"

/* The row of the `arrlenrec` document (fixture/arrlenrec.h): a reply member whose example is an Array answers its
   `length` writes as an Array does, with Chrome's values. */
static void probes_arrlenrec(const char *js, Probe *tab, int *n) {
    const char *a_why = NULL; int a_tt = 1;
    fold_row(&a_tt, &a_why, !!strstr(js, "\"/api/arrlen-set"),
             "NOT REACHED: there is no /api/arrlen-set record, so a `length` write over the record aborted");
    fold_row(&a_tt, &a_why,
             param_value_only_undriven(js, "/api/arrlen-set", "s", "1.true.true.true.false.false.4.2.2.true"),
             "the record's `length` writes did not answer Chrome's 1.true.true.true.false.false.4.2.2.true");
    const Probe rows[] = {
        { "arrlenrec", a_tt, "/api/arrlen-set", SESS_EXPLORE, a_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_arrlenrec);
