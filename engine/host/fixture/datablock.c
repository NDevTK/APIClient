#include "test_forced_rows.h"

/* The rows of the `datablock` document (fixture/datablock.h). */
static void probes_datablock(const char *js, Probe *tab, int *n) {
    const char *why = NULL, *owhy = NULL, *mwhy = NULL; int tt = 1, ot = 1, mt = 1;

    fold_row(&tt, &why, !!strstr(js, "\"/api/db-admin\""), "a gate over a served block's member did not fork");
    fold_row(&tt, &why, !!strstr(js, "\"/api/db-second\""), "a gate over the second block's member did not fork");
    fold_value_only(&ot, &owhy, js, "/api/db-own", "a", "x1", "a text the page composed is not its own bytes");
    fold_value_only(&ot, &owhy, js, "/api/db-own", "b", "x2", "a text the page composed is not its own bytes");
    fold_row(&ot, &owhy, !strstr(js, "\"/api/db-bad\""),
             "a gate over the text the page wrote over a served block forked: the text is the page's");
    fold_row(&mt, &mwhy, !!strstr(js, "\"/api/db-done\""), "NOT REACHED: the fetched markup was not parsed");
    fold_row(&mt, &mwhy, !!strstr(js, "\"/api/db-beta\""), "a gate over a block in fetched markup did not fork");
    const Probe rows[] = { { "datablock-served", tt, "/api/db-admin", SESS_EXPLORE, why },
                           { "datablock-own", ot, "/api/db-own", SESS_EXPLORE, owhy },
                           { "datablock-markup", mt, "/api/db-beta", SESS_EXPLORE, mwhy } };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_datablock);
