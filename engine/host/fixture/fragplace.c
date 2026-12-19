#include "test_forced_rows.h"

/* The rows of the `fragplace` document. */
static void probes_fragplace(const char *js, Probe *tab, int *n) {
    /* The same fork, asked after the feed while the setter clears its target, and inside §14.4's XML parse: both
       arms finish the operation, so each record carries the whole result. */
    const char *fragplace_why = NULL;
 int fragplace_tt = 1;
    fold_row(&fragplace_tt, &fragplace_why, !!strstr(js, "\"/api/fragplace\""),
             "NOT REACHED: there is no /api/fragplace record at all, so no arm finished the setter");
    fold_row(&fragplace_tt, &fragplace_why,
             param_value_is(js, "/api/fragplace", "v", "1") && param_value_is(js, "/api/fragplace", "t", "x"),
             "the /api/fragplace record does not carry the replaced children — an arm finished the setter with "
             "old children left or the new one missing");
    const Probe rows[] = {
        { "frag-place", fragplace_tt, "/api/fragplace", SESS_EXPLORE, fragplace_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_fragplace);
