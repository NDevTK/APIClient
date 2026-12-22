#include "test_forced_rows.h"
#include "fixture/transitionhidden.h"

/* The rows of the `transitionhidden` document (fixture/transitionhidden.h). transition-hidden: the elements a style change
   event starts transitions on, as Chrome 159's. transition-hidden-fork: each world's menu is its own. */
static void probes_transitionhidden(const char *js, Probe *tab, int *n) {
    const char *fk_why = NULL;
    int fk = 1;

    fold_row(&fk, &fk_why, param_value_is(js, "/api/transitionhiddenfork", "w", "SHUT"),
             "no world hid the menu and started nothing on the element in it");
    fold_row(&fk, &fk_why, param_value_is(js, "/api/transitionhiddenfork", "w", "OPEN"),
             "no world left the menu shown and started the transition of the element in it");
    fold_row(&fk, &fk_why, param_value_count(js, "/api/transitionhiddenfork", "w") == 2,
             "the fork did not end in exactly two worlds");
    const Probe rows[] = {
        { "transition-hidden", page_verdict(js, "/api/transitionhidden", "TRANSITIONHIDDEN"), "/api/transitionhidden",
          SESS_EXPLORE },
        { "transition-hidden-fork", fk, "/api/transitionhiddenfork", SESS_EXPLORE, fk_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_transitionhidden);
