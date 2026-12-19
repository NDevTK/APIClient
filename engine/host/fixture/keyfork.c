#include "test_forced_rows.h"

/* The rows of the `keyfork` document (fixture/keyfork.h): each handler the table holds, and the miss, is an arm
   the page's own control flow reaches. */
static void probes_keyfork(const char *js, Probe *tab, int *n) {
    static const char *const url[] = { "/api/kf-inbox", "/api/kf-settings", "/api/kf-none" };
    static const char *const name[] = { "kf-inbox", "kf-settings", "kf-none" };
    Probe rows[3];

    for (int i = 0; i < 3; i++) {
        const char *why = NULL;
        int tt = 1;

        fold_row(&tt, &why, emitted_record_has(js, url[i], "\"driven\":false"),
                 "the arm of kfRoutes[location.hash.slice(1)] that reaches this request was never the page's own "
                 "act: the read answered one unknown rather than one arm per key the table holds and one for none");
        rows[i] = (Probe){ name[i], tt, url[i], SESS_EXPLORE, why };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_keyfork);
