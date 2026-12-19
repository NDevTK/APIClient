#include "test_forced_rows.h"

static void probes_requestroute(const char *js, Probe *tab, int *n) {
    static const char *const acts[2] = {
        "\"acts\":[" RQ_CLICK("rrGoBtn") "," RQ_CLICK("rrGoBtn") "," RQ_CLICK("rrGoBtn") "," RQ_CLICK("rrGoBtn") "]",
        "\"acts\":[" RQ_CLICK("rdGoBtn") "," RQ_CLICK("rdGoBtn") "," RQ_CLICK("rdGoBtn") "," RQ_CLICK("rdGoBtn") "]",
    };
    const char *why[2] = { NULL, NULL };
    int tt[2] = { 1, 1 };

    for (int i = 0; i < 2; i++) {
        char src[1024] = "";
        int has = s_rooted_source(js, "request", "[go]", src, sizeof src);

        fold_row(&tt[i], &why[i], has && s_stage(js, "request", src) == S_FIRED,
                 "the click-sent request whose host a query value decides did not fire");
        fold_row(&tt[i], &why[i], has && s_field(js, "request", src, acts[i]),
                 "the click-sent request's finding does not state its clicks as its whole route");
    }
    const Probe rows[] = {
        { "rr-go-fired-with-acts", tt[0], "rrGoBtn", SESS_EXPLORE, why[0] },
        { "rd-go-fired-with-acts", tt[1], "rdGoBtn", SESS_EXPLORE, why[1] },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_requestroute);
