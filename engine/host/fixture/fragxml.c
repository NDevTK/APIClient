#include "test_forced_rows.h"

/* The rows of the `fragxml` document. */
static void probes_fragxml(const char *js, Probe *tab, int *n) {
    const char *fragxml_why = NULL;
 int fragxml_tt = 1;
    fold_row(&fragxml_tt, &fragxml_why, !!strstr(js, "\"/api/fragxml\""),
             "NOT REACHED: there is no /api/fragxml record at all, so no arm finished the XML fragment parse");
    fold_row(&fragxml_tt, &fragxml_why,
             param_value_is(js, "/api/fragxml", "v", "50001") && param_value_is(js, "/api/fragxml", "t", "tail"),
             "the /api/fragxml record does not carry the whole XML parse — an arm finished it with items missing");
    const Probe rows[] = {
        { "frag-xml", fragxml_tt, "/api/fragxml", SESS_EXPLORE, fragxml_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_fragxml);
