#include "test_forced_rows.h"
#include "core/frame/location_source.h"

/* The rows of the `sparoute` document (fixture/sparoute.h); the chunk's witnesses are in TF_SERVED's body,
   so those rows are keyed by the document's own import of it. */
static void probes_sparoute(const char *js, Probe *tab, int *n) {
    char src[1024] = "";
    int has = s_rooted_source(js, "innerHTML", LOCATION_SEARCH_SRC, src, sizeof src);
    size_t span = 0;
    const char *rec = has ? s_record(js, "innerHTML", src, &span) : NULL;
    const char *rt_why = NULL; int rt_tt = 1;
    fold_row(&rt_tt, &rt_why, !!strstr(js, "\"/api/sr-route\""),
             "NOT REACHED: there is no /api/sr-route record, so `location.hash === '#/reports'` never took its "
             "route arm");
    const char *ck_why = NULL; int ck_tt = 1;
    fold_row(&ck_tt, &ck_why, !!strstr(js, "\"/api/sr-chunk\""),
             "NOT REACHED: there is no /api/sr-chunk record, so the route's chunk was never loaded and evaluated");
    fold_row(&ck_tt, &ck_why, !!strstr(js, "\"/api/sr-mounted\""),
             "the chunk evaluated but its exported srMount was never called from the import's reaction");
    const char *hd_why = NULL; int hd_tt = 1;
    fold_row(&hd_tt, &hd_why, !!strstr(js, "\"/api/sr-click\""),
             "NOT REACHED: there is no /api/sr-click record, so the click handler the chunk registered was never "
             "driven");
    const char *sk_why = NULL; int sk_tt = 1;
    fold_row(&sk_tt, &sk_why, has,
             "NOT REACHED: no innerHTML @S record carries a source rooted in location.search, so the chunk "
             "handler's write was never reached tainted");
    const char *pc_why = NULL; int pc_tt = 1;
    fold_row(&pc_tt, &pc_why, has && s_stage(js, "innerHTML", src) == S_FIRED,
             "the innerHTML <- location.search search did not fire a PoC");
    fold_row(&pc_tt, &pc_why, rec && memmem(rec, span, "#/reports", 9) != NULL,
             "the PoC does not state the `#/reports` fragment its route needs beside the query");
    const Probe rows[] = {
        { "sr-route", rt_tt, "/api/sr-route", SESS_EXPLORE, rt_why },
        { "sr-chunk", ck_tt, "'/chunk/srreports.js'", SESS_EXPLORE, ck_why },
        { "sr-handler", hd_tt, "m.srMount(", SESS_EXPLORE, hd_why },
        { "sr-sink", sk_tt, "'srView'", SESS_EXPLORE, sk_why },
        { "sr-poc", pc_tt, "'#/reports'", SESS_EXPLORE, pc_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_sparoute);
