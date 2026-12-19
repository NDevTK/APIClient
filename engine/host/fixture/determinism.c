#include "test_forced_rows.h"
#include "core/frame/location_source.h"

/* The rows of the `determinism` document (fixture/determinism.h): the exploring session fires the fragment's write
   with a recipe and emits both requests, and a fresh instance re-fires that recipe without diverging (a re-fire's
   path is a candidate's, whose requests are not the surface's). Whether two instances agree is
   engine/determinism.mjs's question, asked across processes. */
static void probes_determinism(const char *js, Probe *tab, int *n) {
    char hs[1024] = "";
    int hh = s_rooted_source(js, "innerHTML", LOCATION_HASH_SRC, hs, sizeof hs);
    int path = !!strstr(js, "\"/api/dt-path\""), clock = !!strstr(js, "\"/api/dt-clock\"");
    const char *f_why = NULL, *q_why = NULL, *r_why = NULL, *c_why = NULL, *w = "postMessage(" TF_REFIRE_FRESH ",";
    int f_tt = 1, q_tt = 1, r_tt = 1, c_tt = 1;

    fold_row(&f_tt, &f_why, hh && s_stage(js, "innerHTML", hs) == S_FIRED,
             "NOT REACHED: no fired innerHTML PoC is rooted in location.hash, so dtOut's write never fired");
    fold_row(&f_tt, &f_why, strstr(js, "\"recipe\":\"") != NULL, "dtOut's fired finding states no recipe");
    fold_row(&q_tt, &q_why, path && clock, "the page's two requests were not both emitted");
    fold_row(&r_tt, &r_why, rf_record_has(js, TF_REFIRE_FRESH, 0, w) == 1 && rf_record_has(js, TF_REFIRE_FRESH, 1, w) == 1,
             "the fresh instance's re-fire of the recipe states no poc and attack carrying its own marker");
    fold_row(&r_tt, &r_why, !strstr(js, "\"diverged\":"), "the fresh instance's re-fire diverged from its recipe");
    /* The root's `dtexp` cookie carries a Max-Age, so its receipt read the clock before any script ran; it is
       live when the page reads it. */
    fold_row(&c_tt, &c_why, param_value_is(js, "/api/dt-clock", "c", "live"),
             "NOT REACHED: no /api/dt-clock states the root's expiring `dtexp` cookie live, so its receipt, the "
             "instance's first read of the clock, did not reach the page");
    const Probe rows[] = {
        { "dt-fired", f_tt, "dtOut", SESS_EXPLORE, f_why },
        { "dt-cookie-expiry", c_tt, "/api/dt-clock", SESS_EXPLORE, c_why },
        { "dt-requests", q_tt, "/api/dt-path", SESS_EXPLORE, q_why },
        { "dt-refired", r_tt, "dtOut", SESS_REFIRE, r_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_determinism);
