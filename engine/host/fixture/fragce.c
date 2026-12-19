#include "test_forced_rows.h"

/* The rows of the `fragce` document. */
static void probes_fragce(const char *js, Probe *tab, int *n) {
    /* A defined custom element written through a connected element's innerHTML: its constructor runs at the
       setter's [CEReactions] epilogue, after the placement, so it sees every child and the element is upgraded. */
    const char *fragce_why = NULL;
 int fragce_tt = 1;
    fold_row(&fragce_tt, &fragce_why, !!strstr(js, "\"/api/fragce\""),
             "NOT REACHED: there is no /api/fragce record at all, so no arm finished the setter");
    fold_row(&fragce_tt, &fragce_why,
             param_value_is(js, "/api/fragce", "v", "3") && param_value_is(js, "/api/fragce", "u", "true"),
             "the /api/fragce record does not say the constructor ran once, after all three children were placed, "
             "and upgraded the element");
    const Probe rows[] = {
        { "frag-ce", fragce_tt, "/api/fragce", SESS_EXPLORE, fragce_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_fragce);
