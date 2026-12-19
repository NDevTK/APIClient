#include "test_forced_rows.h"
#include "core/frame/location_source.h"

/* The rows of the `closureflag` document (fixture/closureflag.h): the query parameter reaches markup only in a
   world where the message that sets the closure's flag precedes the click. */
static void probes_closureflag(const char *js, Probe *tab, int *n) {
    char src[1024] = "";
    int has = s_rooted_source(js, "innerHTML", LOCATION_SEARCH_SRC, src, sizeof src);
    const char *ca_why = NULL, *cs_why = NULL, *cu_why = NULL, *ck_why = NULL, *cp_why = NULL;
    int ca_tt = 1, cs_tt = 1, cu_tt = 1, ck_tt = 1, cp_tt = 1;
    fold_row(&ca_tt, &ca_why, !!strstr(js, "\"/api/cf-armed\""),
             "NOT REACHED: there is no /api/cf-armed record, so no message whose data equals 'cf-unlock' reached "
             "cfMessage");
    fold_row(&cs_tt, &cs_why, !!strstr(js, "\"/api/cf-show-armed\""),
             "NOT REACHED: there is no /api/cf-show-armed record, so cfShowClick was never driven in a world where "
             "the message had already set the closure's flag");
    fold_row(&cu_tt, &cu_why, !!strstr(js, "\"/api/cf-show-unarmed\""),
             "NOT REACHED: there is no /api/cf-show-unarmed record, so cfShowClick was never driven in a world "
             "without the message");
    fold_row(&ck_tt, &ck_why, has,
             "NOT REACHED: no innerHTML @S record's source is rooted in location.search, so the write in "
             "cfShowClick was never reached tainted");
    fold_row(&cp_tt, &cp_why, has && s_stage(js, "innerHTML", src) == S_FIRED,
             "the innerHTML <- location.search search did not fire a PoC");
    fold_row(&cp_tt, &cp_why,
             has && s_field(js, "innerHTML", src, "\"deliveryPrefix\":\"?\"") &&
             s_field(js, "innerHTML", src, "\"deliveryKey\":\"q\""),
             "the PoC does not state its delivery as the query's `q` parameter");
    fold_row(&cp_tt, &cp_why,
             has && s_names_in_order(js, "innerHTML", src, "\"data\":\"cf-unlock\"", "\"handler\":\"cfShowClick\""),
             "the PoC does not state a message whose data is 'cf-unlock' followed by the click on cfShowClick, so "
             "it cannot be reproduced by delivering the query alone");
    const Probe rows[] = {
        { "cf-msg-armed", ca_tt, "cfMessage", SESS_EXPLORE, ca_why },
        { "cf-click-after-msg", cs_tt, "cfMessage", SESS_EXPLORE, cs_why, .gate = "cf-msg-armed" },
        { "cf-click-without-msg", cu_tt, "cfMessage", SESS_EXPLORE, cu_why },
        { "cf-sink", ck_tt, "cfMessage", SESS_EXPLORE, ck_why },
        { "cf-poc", cp_tt, "cfMessage", SESS_EXPLORE, cp_why, .gate = "cf-sink" },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_closureflag);
