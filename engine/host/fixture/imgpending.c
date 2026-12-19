#include "test_forced_rows.h"

/* The rows of the `imgpending` document (fixture/imgpending.h); Chrome 155.0.8059.84 and Firefox 158.0.1 give
   every value they expect. */
static void probes_imgpending(const char *js, Probe *tab, int *n) {
    static const struct { const char *key, *want, *why; } ROWS[] = {
        { "l1", "1x1:A", "HTML §4.8.4.3.5: the first image's load does not report its 1x1 natural size" },
        { "l2", "2x3:B:true",
          "HTML §4.8.4.3.5: the pending request was not upgraded to the current one when it loaded" },
        { "err", "C:0:true",
          "HTML §4.8.4.3.5: a corrupt pending request was not upgraded to a broken current request" },
        { "n", "2_1",
          "HTML §4.8.4.3.5: the same address set again while pending was not returned from (one load each)" },
    };
    const char *ip_why = NULL; int ip_tt = !!strstr(js, "\"/api/imgpending\"");
    unsigned i;

    fold_row(&ip_tt, &ip_why, ip_tt,
             "NOT REACHED: there is no /api/imgpending record at all, so the document aborted before its fetch");
    for (i = 0; i < COUNTOF(ROWS); i++)
        fold_row(&ip_tt, &ip_why, param_value_is(js, "/api/imgpending", ROWS[i].key, ROWS[i].want), ROWS[i].why);
    const Probe rows[] = {
        { "img-pending-request", ip_tt, "/api/imgpending", SESS_EXPLORE, ip_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_imgpending);
