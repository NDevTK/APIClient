#include "test_forced_rows.h"

/* The rows of the `fragscript` document. */
static void probes_fragscript(const char *js, Probe *tab, int *n) {
    /* The fragment members' two ways into the page's code, both after DOM §4.2.3 insert's per-node loop: a
       `script` target's children changed steps, and setHTMLUnsafe's runScripts post-connection steps. */
    const char *fragscript_why = NULL;
 int fragscript_tt = 1;
    fold_row(&fragscript_tt, &fragscript_why, !!strstr(js, "\"/api/fragscript\""),
             "NOT REACHED: there is no /api/fragscript record at all, so the script's children changed steps "
             "never ran it");
    fold_row(&fragscript_tt, &fragscript_why, param_value_is(js, "/api/fragscript", "v", "1"),
             "the /api/fragscript record does not say the script ran with its one Text child in place");
    fold_row(&fragscript_tt, &fragscript_why, param_value_is(js, "/api/fragscriptu", "w", "3"),
             "the /api/fragscriptu record does not say the runScripts script ran after all three of its target's "
             "children were inserted — DOM §4.2.3 insert runs the post-connection steps after its per-node loop");
    const Probe rows[] = {
        { "frag-script", fragscript_tt, "/api/fragscript", SESS_EXPLORE, fragscript_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_fragscript);
