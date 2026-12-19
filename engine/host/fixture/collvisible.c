#include "test_forced_rows.h"

/* The rows of the `collvisible` document (fixture/collvisible.h): an HTMLCollection's named property is invisible
   under a prototype member of the same name. */
static void probes_collvisible(const char *js, Probe *tab, int *n) {
    const char *vs_why = NULL; int vs_tt = 1;
    fold_row(&vs_tt, &vs_why, param_value_is(js, "/api/collvisible", "l", "number") &&
                              param_value_is(js, "/api/collvisible", "i", "function") &&
                              param_value_is(js, "/api/collvisible", "z", "1") &&
                              param_value_is(js, "/api/collvisible", "n", "1") &&
                              param_value_is(js, "/api/collvisible", "o", "1"),
             "an HTMLCollection holding elements with ids `length` and `item` answered an element for a prototype "
             "member's name, or lost the named property `vsZ` or namedItem('item')");
    const Probe rows[] = {
        { "collection-named-visibility", vs_tt, "/api/collvisible", SESS_EXPLORE, vs_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_collvisible);
