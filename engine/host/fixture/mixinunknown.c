#include "test_forced_rows.h"

/* The rows of the `mixinunknown` document: an unknown String argument of a ChildNode/ParentNode member becomes a
   Text node, alone and inside the fragment (DOM §4.2.6 convert nodes into a node). */
static void probes_mixinunknown(const char *js, Probe *tab, int *n) {
    const char *why = NULL;
    int tt = 1;

    fold_row(&tt, &why, !!strstr(js, "\"/api/mu-done"),
             "NOT REACHED: no /api/mu-done record, so no flow finished append and replaceChildren over the unknown");
    fold_row(&tt, &why, param_value_is(js, "/api/mu-done", "n", "2"),
             "DOM §4.2.6: replaceChildren('a', unknown) did not leave two children, one per converted argument");
    const Probe rows[] = {
        { "mixinunknown-text", tt, "muQ", SESS_EXPLORE, why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_mixinunknown);
