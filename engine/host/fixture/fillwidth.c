#include "test_forced_rows.h"

/* The rows of the `fillwidth` document (fixture/fillwidth.h): CSS 2.2 §9.4.2's line box width for a run that
   breaks, resolved over §10.1's containing block chain through a flex item's used main size. */
static void probes_fillwidth(const char *js, Probe *tab, int *n) {
    const char *fw_why = NULL; int fw_tt = 1;
    fold_row(&fw_tt, &fw_why, !!strstr(js, "\"/api/fillwidth\""),
             "NOT REACHED: no /api/fillwidth record, so the document aborted before its fetch");
    fold_row(&fw_tt, &fw_why, param_value_is(js, "/api/fillwidth", "d", "30"),
             "CSS 2.2 §9.4.2: two words in a 200px line box are not two lines one 30px pitch apart");
    const Probe rows[] = {
        { "fill-width", fw_tt, "/api/fillwidth", SESS_EXPLORE, fw_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_fillwidth);
