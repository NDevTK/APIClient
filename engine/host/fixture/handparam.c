#include "test_forced_rows.h"
#include "core/frame/location_source.h"

static Probe hp_fired(const char *js, const char *name, const char *sink, const char *trace, const char *why) {
    const char *const one[] = { LOCATION_SEARCH_SRC };
    const int tt = s_fired_with(js, sink, one, 1);

    return (Probe){ name, tt, trace, SESS_EXPLORE, tt ? NULL : why };
}

/* The rows of the `handparam` document (fixture/handparam.h). */
static void probes_handparam(const char *js, Probe *tab, int *n) {
    const char *why = NULL;
    int tt = 1;

    fold_row(&tt, &why, param_value_is(js, "/api/hp/ran", "r", "ran"), "the program did not run to its end");
    const Probe rows[] = {
        { "handparam-ran", tt, "/api/hp/ran", SESS_EXPLORE, why },
        hp_fired(js, "handparam-other", "innerHTML", "hpOut.innerHTML",
                 "no PoC fired at a sink behind another parameter's truthiness: the address gave it a name and no "
                 "value"),
        hp_fired(js, "handparam-own", "location", "hpLink.click()",
                 "no `javascript:` PoC fired at the link behind the parameter's own truthiness: what the gate asks "
                 "was put in front of the payload"),
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_handparam);
