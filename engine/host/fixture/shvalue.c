#include "test_forced_rows.h"

/* The row of the `shvalue` document (fixture/shvalue.h): a pushed route read out of a reply comes back from a
   traversal as the address value, so location.pathname still forks over the reply: the observed run answers
   Chrome's `same`, and a world where the route is not `/a` reaches the other arm. */
static void probes_shvalue(const char *js, Probe *tab, int *n) {
    const char *v_why = NULL; int v_tt = 1;
    fold_row(&v_tt, &v_why, !!strstr(js, "\"/api/shvalsame"),
             "NOT REACHED: there is no /api/shvalsame record, so the traversal back to the pushed entry never "
             "answered Chrome's `same`");
    fold_row(&v_tt, &v_why, !!strstr(js, "\"/api/shvalother"),
             "there is no /api/shvalother record: after back and forward the pushed entry's URL was installed as "
             "bytes, so location.pathname no longer forked over the reply's route");
    const Probe rows[] = {
        { "shvalue", v_tt, "/api/shvalsame", SESS_EXPLORE, v_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_shvalue);
