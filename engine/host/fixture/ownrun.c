#include "test_forced_rows.h"

/* The rows of the `ownrun` document (fixture/ownrun.h). A record stands where it was first made, so the endpoints
   before the page's own are the worlds that finished ahead of it. */
static void probes_ownrun(const char *js, Probe *tab, int *n) {
    const char *own = strstr(js, "\"/api/orend-own\"");
    const char *why = NULL, *awhy = NULL; int tt = 1, at = 1;
    int before = 0, routes = 0;

    for (int i = 0; i < 20; i++) {
        char url[32];
        const char *r;

        snprintf(url, sizeof url, "\"/api/orend-%d\"", i);
        r = strstr(js, url);
        routes += r != NULL;
        before += r != NULL && own != NULL && r < own;
    }
    fold_row(&tt, &why, own != NULL, "NOT REACHED: the page's own run made no request");
    fold_row(&tt, &why, before <= 2,
             "more than two explored worlds finished before the page's own run did, so it did not receive half of the "
             "work while it could run");
    fold_row(&at, &awhy, routes == 20, "an explored route's world made no request");
    const Probe rows[] = { { "ownrun-share", tt, "/api/orend-", SESS_EXPLORE, why },
                           { "ownrun-routes", at, "'/or/'", SESS_EXPLORE, awhy } };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_ownrun);
