#include "test_forced_rows.h"

/* The rows of the `writeshapes` document (fixture/writeshapes.h): each arm ends with a request that names every state it
   read wrong, and `held` where there is none. */
static void probes_writeshapes(const char *js, Probe *tab, int *n) {
    const char *why_quiet = NULL, *why_wrote = NULL, *why_made = NULL;
    int quiet = 1, wrote = 1, made = 1;

    fold_row(&quiet, &why_quiet, !!strstr(js, "\"/api/writeshapes/quiet/held\""),
             "the arm that wrote nothing read another arm's write, or never ended (its request names the state)");
    fold_row(&wrote, &why_wrote, !!strstr(js, "\"/api/writeshapes/write/held\""),
             "the arm that wrote lost a write of its own, or never ended (its request names the state)");
    fold_row(&made, &why_made, !strstr(js, "/api/writeshapes/absent"),
             "a state could not be made at all (the request names it)");
    const Probe rows[] = {
        { "write-shapes-quiet", quiet, "/api/writeshapes/", SESS_EXPLORE, why_quiet },
        { "write-shapes-wrote", wrote, "/api/writeshapes/", SESS_EXPLORE, why_wrote },
        { "write-shapes-made", made, "/api/writeshapes/", SESS_EXPLORE, why_made },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_writeshapes);
