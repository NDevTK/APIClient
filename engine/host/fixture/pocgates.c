#include "test_forced_rows.h"

/* The rows of the `pocgates` document (fixture/pocgates.h): the gated sink's PoC states the fragment and the
   second tuple its path pinned, and the stored-value sink's PoC is labelled a precondition and names no
   storage source among its pinned sources. */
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
    fold_row(&sp_tt, &sp_why, hn && s_stage(js, "innerHTML", ns) == S_FIRED,
             "the innerHTML <- window.name search did not fire a PoC");
    fold_row(&sp_tt, &sp_why, hn && s_field(js, "innerHTML", ns, ",\"precondition\":\"same-origin\""),
             "the PoC whose path took the arm where this origin's storage holds `beta` is not labelled with that "
             "precondition");
    fold_row(&sp_tt, &sp_why,
             hn && s_field(js, "innerHTML", ns, "\"step\":\"state\",\"source\":\"localStorage[\\\"pgMode\\\"]\","
                                                "\"value\":\"beta\",\"by\":[]"),
             "the attack does not state the stored value its path needs, and that nobody but the site sets it");
    /* Each PoC states its minimal input classes: the gated one the fragment its path pinned as one exact value,
       the stored-value one its root alone, a string domain; and the stored-value one the stored key it took as
       present among the state its fired path assumed. */
    const char *gi_why = NULL; int gi_tt = 1;
    fold_row(&gi_tt, &gi_why, hq && s_field(js, "innerHTML", qs, "{\"source\":\"location.hash\",\"class\":\"exact\"}"),
             "the gated PoC does not state the fragment its path pinned as one exact value");
    const char *si_why = NULL; int si_tt = 1;
    fold_row(&si_tt, &si_why,
             hn && s_field(js, "innerHTML", ns, "\"inputClass\":[{\"source\":\"window.name\",\"class\":\"domain\"}]"),
             "the stored-value PoC does not state its root, window.name, as its one source and a string domain");
    const char *sa_why = NULL; int sa_tt = 1;
    fold_row(&sa_tt, &sa_why,
             hn && s_field(js, "innerHTML", ns, "\"assumes\":[]"),
             "the stored-value PoC calls the value a step sets an assumption");
    const Probe rows[] = {
        { "pg-gated", gt_tt, "/api/pg-gated", SESS_EXPLORE, gt_why },
        { "pg-gates-poc", gp_tt, "pgParams.get('q')", SESS_EXPLORE, gp_why },
        { "pg-stored", st_tt, "/api/pg-stored", SESS_EXPLORE, st_why },
        { "pg-stored-pre", sp_tt, "'pgPre').innerHTML = window.name", SESS_EXPLORE, sp_why },
        { "pg-gates-input", gi_tt, "pgParams.get('q')", SESS_EXPLORE, gi_why, .gate = "pg-gates-poc" },
        { "pg-stored-input", si_tt, "'pgPre').innerHTML = window.name", SESS_EXPLORE, si_why },
        { "pg-stored-assumes", sa_tt, "'pgPre').innerHTML = window.name", SESS_EXPLORE, sa_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_pocgates);
