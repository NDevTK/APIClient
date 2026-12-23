#include "test_forced_rows.h"
#include "core/frame/location_source.h"

/* The rows of the `routeclean` document (fixture/routeclean.h): the search is won on the route that rests on nothing. */
static void probes_routeclean(const char *js, Probe *tab, int *n) {
    char src[1024] = "";
    int has = s_rooted_source(js, "innerHTML", LOCATION_HASH_SRC, src, sizeof src);
    const char *why = NULL; int tt = 1;

    fold_row(&tt, &why, has, "NOT REACHED: no innerHTML record is rooted in the source the page hands its sink");
    fold_row(&tt, &why, has && s_stage(js, "innerHTML", src) == S_FIRED,
             "the search did not fire a PoC: its candidates ran only on a route whose fire rests on what no attacker does, or "
             "on one that runs nothing");
    fold_row(&tt, &why, s_field(js, "innerHTML", src, "?live"),
             "the finding does not open the page with the query that shows the write, so it is not the live path's");
    const Probe rows[] = { { "rcln-fired", tt, "rclnOut", SESS_EXPLORE, why } };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_routeclean);
