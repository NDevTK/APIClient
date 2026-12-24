#include "test_forced_rows.h"

/* The rows of the documents of fixture/metarefresh.h. */
static void probes_metarefresh(const char *js, Probe *tab, int *n) {
    static const struct { const char *row, *ask, *went; } ROW[] = {
        { "meta-refresh", "/api/mr/where", "bothh0,hdr0,now0" },
        { "refresh-stated", "/api/mr/stated", "ins0,js0,q%27x0,twob0" },
        { "refresh-ended", "/api/mr/ended", "frag1,navb1,rm0" },
        { "refresh-stopped", "/api/mr/stopped", "later1" },
        { "refresh-again", "/api/mr/again", "again0" },
    };
    Probe rows[COUNTOF(ROW)];

    for (size_t i = 0; i < COUNTOF(ROW); i++)
        rows[i] = (Probe){ ROW[i].row, param_value_only_observed(js, ROW[i].ask, "r", ROW[i].went), ROW[i].ask, SESS_EXPLORE,
                           "NOT REACHED, or a declarative refresh did not go where Chrome's goes" };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_metarefresh);

static void probes_metaredirect(const char *js, Probe *tab, int *n) {
    const Probe rows[] = {
        { "meta-redirect", strstr(js, "/api/mt/to") != NULL, "mtMeta", SESS_EXPLORE,
          "NOT REACHED: the refresh the page's address decides was not followed" },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_metaredirect);
