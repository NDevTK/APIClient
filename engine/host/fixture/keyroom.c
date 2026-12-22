#include <stdio.h>

#include "test_forced_rows.h"

/* One key-room document's two answers (fixture/keyroom.h): its worlds' requests at `url`, and that it sold. */
static void keyroom_rows(const char *js, const char *url, int *tt, const char **why, int *st, const char **swhy) {
    *tt = *st = 1;
    for (int i = 0; i <= 11; i++) {
        char want[8];

        snprintf(want, sizeof want, "%d", i);
        fold_row(tt, why, param_value_is(js, url, "a", want),
                 "a world was lost: some count of taken arms has no request");
    }
    fold_row(tt, why, param_value_is(js, url, "n", "14011"),
             "a world's object does not hold the shared keys and its own eleven");
    fold_row(st, swhy, tf_census_row(js, "_cold", "sold") > 0,
             "NOT REACHED: the run sold no member, so its room never bound it");
}

static void probes_keyroom(const char *js, Probe *tab, int *n) {
    const char *ww = NULL, *ws = NULL, *tw = NULL, *ts = NULL;
    int wt, wst, tt, tst;

    keyroom_rows(js, "/api/keyroom/wide", &wt, &ww, &wst, &ws);
    keyroom_rows(js, "/api/keyroom/tight", &tt, &tw, &tst, &ts);
    const Probe rows[] = { { "keyroom-every-arm", wt, "/api/keyroom/wide", SESS_EXPLORE, ww },
                           { "keyroom-sold", wst, "/api/keyroom/wide", SESS_EXPLORE, ws },
                           { "keyroomtight-every-arm", tt, "/api/keyroom/tight", SESS_EXPLORE, tw },
                           { "keyroomtight-sold", tst, "/api/keyroom/tight", SESS_EXPLORE, ts } };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_keyroom);
