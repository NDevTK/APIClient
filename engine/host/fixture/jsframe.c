#include "test_forced_rows.h"

/* The row of the `jsframe` document (fixture/jsframe.h): a markup `<iframe src="javascript:…">` runs its program
   once in its initial about:blank and fires one `load`, as Chrome does. */
static void probes_jsframe(const char *js, Probe *tab, int *n) {
    const char *w = NULL; int tt = 1;

    fold_row(&tt, &w, !!strstr(js, "\"/api/jsf-done"),
             "NOT REACHED: there is no /api/jsf-done record, so the page did not reach its timer");
    fold_value_only(&tt, &w, js, "/api/jsf-done", "ran", "1",
                    "the frame's javascript: URL did not run exactly once");
    fold_value_only(&tt, &w, js, "/api/jsf-done", "loads", "1",
             "the frame's load event did not fire exactly once — §7.4.2.3.2's null arm runs the iframe load event "
                    "steps for initialInsertion");
    fold_value_only(&tt, &w, js, "/api/jsf-done", "href", "about:blank",
                    "the frame is not showing its initial about:blank");
    probes_append(tab, n, (Probe[]){ { "jsframe-load", tt, "/api/jsf-done", SESS_EXPLORE, w } }, 1);
}

TF_ROWS(probes_jsframe);
