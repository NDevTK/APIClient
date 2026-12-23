#include "test_forced_rows.h"

/* The rows of the `routelater` document (fixture/routelater.h): the write is proven with the second message, and no second
   record states the forced path's first one beside it. */
static void probes_routelater(const char *js, Probe *tab, int *n) {
    char src[1024] = "";
    int has = s_rooted_source(js, "innerHTML", "message.data", src, sizeof src), records = 0;
    const char *why = NULL; int tt = 1;

    for (const char *p = js; (p = strstr(p, "}.rlHtml\",")) != NULL; p++) records++;
    fold_row(&tt, &why, has, "NOT REACHED: no innerHTML record is rooted in the message the page hands its sink");
    fold_row(&tt, &why, has && s_stage(js, "innerHTML", src) == S_FIRED,
             "the search did not fire a PoC: the second message's path was dropped as a sighting of the forced one's");
    const Probe one[] = { { "rlat-fired", tt, "rlOut", SESS_EXPLORE, why },
                          { "rlat-one", records == 1, "rlOut", SESS_EXPLORE,
                            "two events of one listener are stated as two records" } };
    probes_append(tab, n, one, (int)COUNTOF(one));
}

TF_ROWS(probes_routelater);
