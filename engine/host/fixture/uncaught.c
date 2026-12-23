#include "test_forced_rows.h"

/* The rows of the `uncaught` document (fixture/uncaught.h). */
static void probes_uncaught(const char *js, Probe *tab, int *n) {
    const char *why = NULL, *own_why = NULL; int tt = 1, own = 1;

    fold_row(&tt, &why, !!strstr(js, "\"/api/uncaught\""), "NOT REACHED: no idle callback ran after the timers");
    fold_row(&tt, &why, param_value_is(js, "/api/uncaught", "log",
                                       "Emicro11.after.Etimer11.then.Etext11.Elong11.Egone11.Fframe11.Eevery11.Eidle11"),
             "Web IDL \"invoke a callback function\" with \"report\": a callback's throw fired no `error` at its own "
             "realm's global, fired it after a later microtask, or gave a message Chrome does not");
    fold_row(&own, &own_why, tf_err_listed(js, "pageErrorsExplored", "Error: uninvited"),
             "NOT REACHED: no timer of the driven function threw, or its error is filed as the page's own");
    fold_row(&own, &own_why, !tf_err_listed(js, "pageErrorsExplored", "Error: timer"),
             "an error the page's own timer threw is filed as the exploration's");
    const Probe rows[] = { { "uncaught-callbacks", tt, "/api/uncaught", SESS_EXPLORE, why },
                           { "uncaught-whose", own, "ueNever", SESS_EXPLORE, own_why } };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_uncaught);
