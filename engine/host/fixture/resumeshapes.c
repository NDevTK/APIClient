#include "test_forced_rows.h"

/* The rows of the `resumeshapes` document (fixture/resumeshapes.h). A value that came back wrong throws, so each arm's
   record states that every one of them held through its four turns. */
static void probes_resumeshapes(const char *js, Probe *tab, int *n) {
    const char *why = NULL;
    int tt = 1;

    fold_row(&tt, &why, !!strstr(js, "\"/api/resumeshapes/plain\"") && !!strstr(js, "\"/api/resumeshapes/other\""),
             "NOT REACHED: an arm holding the shapes ended before its last turn");
    const Probe rows[] = {
        { "resume-shapes", tt, "/api/resumeshapes/", SESS_EXPLORE, why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_resumeshapes);
