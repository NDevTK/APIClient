#include "test_forced_rows.h"

/* The row of the `scrollroot` document (fixture/scrollroot.h). */
static void probes_scrollroot(const char *js, Probe *tab, int *n) {
    static char said[1200];
    const int ok = param_value_is(js, "/api/scrollroot", "v", "body.body.null.null.body.body.body.null.null.html.body");
    const Probe rows[] = {
        { "scrollroot", ok, "/api/scrollroot", SESS_EXPLORE,
          rr_why(js, "/api/scrollroot", "scrollingElement is not Chrome's in some document or under some overflow", said, sizeof said) },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_scrollroot);
