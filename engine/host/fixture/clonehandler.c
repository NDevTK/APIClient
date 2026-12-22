#include "test_forced_rows.h"

/* The rows of the `clonehandler` document (fixture/clonehandler.h). */
static void probes_clonehandler(const char *js, Probe *tab, int *n) {
    const char *why = NULL; int tt = 1;

    fold_row(&tt, &why, param_value_is(js, "/api/ch/clone", "l", "row2_row1_function"),
             "a clone of an element with an inline handler does not run it");
    const Probe made[] = { { "clonehandler-clone", tt, "id='chT'", SESS_EXPLORE, why } };
    probes_append(tab, n, made, 1);

    why = NULL; tt = 1;
    FORK_ROW(js, &tt, &why, "/api/ch/world", "l", "the handlers of an element and of a clone made before", "kept_kept",
             "kept_changed");
    const Probe world[] = { { "clonehandler-world", tt, "chB.setAttribute", SESS_EXPLORE, why } };
    probes_append(tab, n, world, 1);

    why = NULL; tt = 1;
    fold_row(&tt, &why, rr_has(js, "https://x.test/p?q=v", (const char *const[]){ "\"door\":\"navigation\"", NULL }),
             "a form with no action was not submitted to its document's address");
    const Probe form[] = { { "clonehandler-form", tt, "id='chF'", SESS_EXPLORE, why } };
    probes_append(tab, n, form, 1);
}

TF_ROWS(probes_clonehandler);
