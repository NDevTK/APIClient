#include "test_forced_rows.h"

/* The row of the `framemargin` document (fixture/framemargin.h): a cross-origin child's body takes its container
   frame element's `marginheight` as its top margin and the 8px default for the left one. */
static void probes_framemargin(const char *js, Probe *tab, int *n) {
    const char *why = NULL; int tt = 1;
    fold_row(&tt, &why, !!strstr(js, "\"/api/fm-margins"),
             "NOT REACHED: there is no /api/fm-margins record, so the document aborted reading its body's margins");
    fold_row(&tt, &why, param_value_is(js, "/api/fm-margins", "top", "20px"),
             "the body's margin-top is not the container frame element's marginheight=20 (HTML §15.3.2)");
    fold_row(&tt, &why, param_value_is(js, "/api/fm-margins", "left", "8px"),
             "the body's margin-left is not §15.3.2's 8px default for a container with no marginwidth pixel length");
    const Probe rows[] = {
        { "frame-margins", tt, "/api/fm-margins", SESS_EXPLORE, why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_framemargin);
