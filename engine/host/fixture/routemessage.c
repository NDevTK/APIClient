#include "test_forced_rows.h"
#include "core/frame/location_source.h"

/* The rows of the `routemessage` document (fixture/routemessage.h): the search is won on the route that rests on nothing. */
static void probes_routemessage(const char *js, Probe *tab, int *n) {
    char src[1024] = "";
    int has = s_rooted_source(js, "innerHTML", "message.data", src, sizeof src);
    const char *why = NULL; int tt = 1;

    fold_row(&tt, &why, has, "NOT REACHED: no innerHTML record is rooted in the source the page hands its sink");
    fold_row(&tt, &why, has && s_stage(js, "innerHTML", src) == S_FIRED,
             "the search did not fire a PoC: its candidates ran only on a route whose fire rests on what no attacker does, or "
             "on one that runs nothing");
    const Probe rows[] = { { "rmsg-fired", tt, "rmOut", SESS_EXPLORE, why } };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_routemessage);
