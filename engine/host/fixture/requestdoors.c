#include "test_forced_rows.h"

/* The rows of the `requestdoors` document (fixture/requestdoors.h): a request whose whole address a query value
   supplies is the request class's finding through every door that sends one, fired by the request leaving the
   engine for the attacker's host and stating the recipe a re-fire runs. The invented control is a query value the
   page never reads, which no request record may be rooted in. */
static void probes_requestdoors(const char *js, Probe *tab, int *n) {
    static const char *const key[4] = { "[img]", "[beacon]", "[script]", "[es]" };
    static const char *const row[4] = { "qd-img", "qd-beacon", "qd-script", "qd-es" };
    const char *why[4] = { NULL, NULL, NULL, NULL }, *x_why = NULL;
    int tt[4] = { 1, 1, 1, 1 }, x_tt = 1, i;
    char src[4][1024], none[1024] = "";

    for (i = 0; i < 4; i++) {
        int has = s_rooted_source(js, "request", key[i], src[i], sizeof src[i]);

        fold_row(&tt[i], &why[i], has, "NOT REACHED: no request-class record is rooted in this door's query value");
        fold_row(&tt[i], &why[i], has && s_stage(js, "request", src[i]) == S_FIRED,
                 "the request whose host this door's query value decides was not seen leaving the engine for the "
                 "attacker's host");
        fold_row(&tt[i], &why[i], has && s_field(js, "request", src[i], "\"recipeDigest\":\""),
                 "the fired request finding states no recipe, so no re-fire can run it");
    }
    fold_row(&x_tt, &x_why, tt[0], "NOT REACHED: the image door's finding is not stated, so the absence of a record "
                                   "rooted in a value the page never reads says nothing");
    fold_row(&x_tt, &x_why, !s_rooted_source(js, "request", "[qdNever]", none, sizeof none),
             "a request-class record is rooted in a query value the page never reads");
    const Probe rows[] = {
        { row[0], tt[0], "qdOut", SESS_EXPLORE, why[0] },
        { row[1], tt[1], "qdOut", SESS_EXPLORE, why[1] },
        { row[2], tt[2], "qdOut", SESS_EXPLORE, why[2] },
        { row[3], tt[3], "qdOut", SESS_EXPLORE, why[3] },
        { "qd-invented", x_tt, "qdOut", SESS_EXPLORE, x_why, .gate = "qd-img" },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_requestdoors);
