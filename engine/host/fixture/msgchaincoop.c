#include "test_forced_rows.h"

/* The rows of the `msgchaincoop` document: msgchain served with COOP same-origin, so no opener route. */
static void probes_msgchaincoop(const char *js, Probe *tab, int *n) {
    char src[192], src2[192];
    int st = s_stage_prefix(js, "innerHTML", "message.data", src, sizeof src);
    int st2 = s_stage_prefix(js, "innerHTML", "{message.data", src2, sizeof src2);
    const char *go_why = NULL, *sink_why = NULL, *noopener_why = NULL;
    int go = 1, sink = 1, noopener = 1;

    if (st2 > st) { st = st2; snprintf(src, sizeof src, "%s", src2); }
    fold_row(&go, &go_why, param_value_is(js, "/api/mccstep", "v", "mccGO"),
             "NOT REACHED: no flow delivered `go` after its own `init` and `cfg`");
    fold_row(&sink, &sink_why, st >= S_SEEN, "NOT REACHED: the markup sink has no @S record over message data");
    fold_row(&noopener, &noopener_why, st >= S_SEEN && !s_field(js, "innerHTML", src, "\"route\":\"opener\"") &&
                                       s_field(js, "innerHTML", src, "\"route\":\"frame\""),
             "the page is served with Cross-Origin-Opener-Policy same-origin, which severs a cross-origin opener, "
             "and came from no response that refuses a cross-origin parent, so its message act must state the "
             "frame route and no opener route");
    const Probe rows[] = {
        { "mcc-msg-sequence", go, "/api/mccstep", SESS_EXPLORE, go_why },
        { "mcc-msg-sink", sink, "mccEl.innerHTML", SESS_EXPLORE, sink_why },
        { "mcc-no-opener-route", noopener, "mccEl.innerHTML", SESS_EXPLORE, noopener_why, .gate = "mcc-msg-sink" },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_msgchaincoop);
