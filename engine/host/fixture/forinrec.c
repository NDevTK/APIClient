#include "test_forced_rows.h"

/* The row of the `forinrec` document (fixture/forinrec.h): for-in over a reply record re-checks each key against
   what the flow holds, so a member deleted before it is processed is skipped and the rest are listed, as the
   record and as a prototype, with Chrome's answer on the run whose record has no further link. */
static void probes_forinrec(const char *js, Probe *tab, int *n) {
    const char *f_why = NULL; int f_tt = 1;
    fold_row(&f_tt, &f_why, !!strstr(js, "\"/api/forinrec-set"),
             "NOT REACHED: there is no /api/forinrec-set record, so a for-in over the reply record aborted");
    fold_row(&f_tt, &f_why, param_value_is(js, "/api/forinrec-set", "k", "a-c") &&
                            param_value_is(js, "/api/forinrec-set", "p", "z-a-c"),
             "no run listed Chrome's keys k=a-c and p=z-a-c: a member deleted before it was processed was listed, "
             "or a held member was skipped");
    const Probe rows[] = {
        { "forinrec", f_tt, "/api/forinrec-set", SESS_EXPLORE, f_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_forinrec);
