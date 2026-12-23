#include "test_forced_rows.h"

/* The rows of the `pocgates` document (fixture/pocgates.h): the gated sink's PoC states the fragment and the
   second tuple its path pinned, and the stored-value sink's fire is no finding, since nothing writes the value. */
static void probes_pocgates(const char *js, Probe *tab, int *n) {
    char qs[1024] = "", ns[1024] = "";
    int hq = s_rooted_source(js, "innerHTML", "[q]", qs, sizeof qs);
    int hn = s_rooted_source(js, "innerHTML", "window.name", ns, sizeof ns);
    const char *gt_why = NULL; int gt_tt = 1;
    fold_row(&gt_tt, &gt_why, !!strstr(js, "\"/api/pg-gated\""),
             "NOT REACHED: there is no /api/pg-gated record, so the arm where the fragment and the `mode` tuple both "
             "matched never ran");
    const char *gp_why = NULL; int gp_tt = 1;
    fold_row(&gp_tt, &gp_why, hq && s_stage(js, "innerHTML", qs) == S_FIRED,
             "the innerHTML <- the query's `q` search did not fire a PoC");
    fold_row(&gp_tt, &gp_why,
             hq && s_field(js, "innerHTML", qs, "{\"source\":\"location.hash\",\"equals\":\"#/r&d\""),
             "the PoC does not state the `#/r&d` fragment its path pinned beside the query");
    fold_row(&gp_tt, &gp_why,
             hq && s_field(js, "innerHTML", qs,
                           "{\"source\":\"{location.search}[mode]\",\"equals\":\"r&d\",\"delivery\":\"address\","
                           "\"deliveryPrefix\":\"?\",\"deliveryKey\":\"mode\"}"),
             "the PoC does not state the `mode` tuple its path pinned as a tuple of the query");
    const char *st_why = NULL; int st_tt = 1;
    fold_row(&st_tt, &st_why, !!strstr(js, "\"/api/pg-stored\""),
             "NOT REACHED: there is no /api/pg-stored record, so the arm where storage holds `beta` never ran");
    const char *sp_why = NULL; int sp_tt = 1;
    fold_row(&sp_tt, &sp_why,
             hn && s_forced(js, "innerHTML", ns, NULL,
                            "[{\"kind\":\"state\",\"name\":\"localStorage[\\\"pgMode\\\"]\"}]"),
             "the innerHTML <- window.name search did not fire, or does not state the stored value its path needs and no "
             "code seen writes");
    /* The gated PoC states its minimal input classes: the fragment its path pinned as one exact value. */
    const char *gi_why = NULL; int gi_tt = 1;
    fold_row(&gi_tt, &gi_why, hq && s_field(js, "innerHTML", qs, "{\"source\":\"location.hash\",\"class\":\"exact\"}"),
             "the gated PoC does not state the fragment its path pinned as one exact value");
    const Probe rows[] = {
        { "pg-gated", gt_tt, "/api/pg-gated", SESS_EXPLORE, gt_why },
        { "pg-gates-poc", gp_tt, "pgParams.get('q')", SESS_EXPLORE, gp_why },
        { "pg-stored", st_tt, "/api/pg-stored", SESS_EXPLORE, st_why },
        { "pg-stored-pre", sp_tt, "'pgPre').innerHTML = window.name", SESS_EXPLORE, sp_why },
        { "pg-gates-input", gi_tt, "pgParams.get('q')", SESS_EXPLORE, gi_why, .gate = "pg-gates-poc" },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_pocgates);
