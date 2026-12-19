#include "test_forced_rows.h"
#include "core/frame/location_source.h"

/* The rows of the `clobber` document (fixture/clobber.h). */
static void probes_clobber(const char *js, Probe *tab, int *n) {
    char hs[1024] = "", us[1024] = "";
    int has_h = s_rooted_source(js, "innerHTML", LOCATION_SEARCH_SRC, hs, sizeof hs);
    int has_u = s_rooted_source(js, "location", LOCATION_SEARCH_SRC, us, sizeof us);
    size_t span = 0;
    const char *rec = has_u ? s_record(js, "location", us, &span) : NULL;
    const char *poc = rec ? memmem(rec, span, "\"poc\":\"", 7) : NULL;
    const char *mw_why = NULL; int mw_tt = 1;
    fold_row(&mw_tt, &mw_why, has_h,
             "NOT REACHED: no innerHTML @S record carries a source rooted in location.search, so the filtered "
             "banner write was never reached tainted");
    fold_row(&mw_tt, &mw_why, has_h && s_field(js, "innerHTML", hs, "\"deliveryKey\":\"banner\""),
             "the banner write's record states no `banner` deliveryKey, so its reproduction would put the payload "
             "in the whole query rather than in the parameter URLSearchParams.get('banner') reads");
    const char *cp_why = NULL; int cp_tt = 1;
    fold_row(&cp_tt, &cp_why, !!strstr(js, "\"/api/cl-plain\""),
             "NOT REACHED: there is no /api/cl-plain record, so the world with no clobbering element never ran");
    const char *cc_why = NULL; int cc_tt = 1;
    fold_row(&cc_tt, &cc_why, !!strstr(js, "\"/api/cl-clobbered\""),
             "NOT REACHED: there is no /api/cl-clobbered record, so no world's `window.clCfg` named an element "
             "the banner markup inserted: clobbering is not modelled over an unknown markup write");
    /* The clobbered arm stands on the banner's query and not on `clCfg` as a free unknown: an absent global
       read as injected page state forks the same witness without any element having been named, beside the
       banner's own decisions or without them. */
    fold_row(&cc_tt, &cc_why, cl_witness_without(js, "/api/cl-clobbered", LOCATION_SEARCH_SRC,
                                                 "\"decision\":\"{clCfg}\""),
             "every witness of the clobbered arm decides `{clCfg}` as a free unknown, so `window.clCfg` was "
             "forked as absent page state rather than reached through an element the banner inserted");
    const char *cl_why = NULL; int cl_tt = 1;
    fold_row(&cl_tt, &cl_why, has_u,
             "NOT REACHED: no location @S record carries a source rooted in location.search, so `clCfg.url` "
             "never reached the navigation tainted by the banner");
    fold_row(&cl_tt, &cl_why, has_u && s_stage(js, "location", us) == S_FIRED,
             "the location <- location.search search did not fire a PoC");
    fold_row(&cl_tt, &cl_why, poc && memmem(poc, span - (size_t)(poc - rec), "clCfg", 5) &&
                              memmem(poc, span - (size_t)(poc - rec), "<", 1),
             "the PoC is not markup naming `clCfg`, so the navigation was not reached through clobbering");
    const Probe rows[] = {
        { "cl-markup-sink", mw_tt, "'clBanner'", SESS_EXPLORE, mw_why },
        { "cl-plain", cp_tt, "/api/cl-plain", SESS_EXPLORE, cp_why },
        { "cl-clobbered", cc_tt, "/api/cl-clobbered", SESS_EXPLORE, cc_why },
        { "cl-poc-markup", cl_tt, "clCfg.url", SESS_EXPLORE, cl_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_clobber);
