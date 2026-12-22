#include "test_forced_rows.h"
#include "test_forced_host.h"

/* The cross-origin peer post: the host raises the latch when the page asks `/api/xdmready`, after its handlers are listening,
   and routes the post once. The peer is cross-origin and is not the origin either handler gates on, so the
   stamped origin is the example and both arms of each `event.origin ===` fork; the pinned arms are what the rows
   read. */
static char g_xdm1_dsrc[TF_DELIVERY_SRC_CAP], g_xdm1_osrc[TF_DELIVERY_SRC_CAP];
static char g_xdm2_dsrc[TF_DELIVERY_SRC_CAP], g_xdm2_osrc[TF_DELIVERY_SRC_CAP];
static int g_xdm_ready, g_xdm_routed;

static void xdmulti_asked(const TfAsk *a) {
    if (!strcmp(a->abs, "https://x.test/api/xdmready")) g_xdm_ready = 1;
}

/* At each consultation; the post is routed once the page asked /api/xdmready. */
static void xdmulti_consult(JSContext *ctx) {
    if (g_xdm_ready && !g_xdm_routed) {
        g_xdm_routed = 1;
        /* Two records in one consultation, so every timeline appends them in post order (engine_route). */
        fixture_post_from_peer(ctx, "xmpeer", "xdmone", "https://peer.example", g_xdm1_dsrc, g_xdm1_osrc, 0);
        fixture_post_from_peer(ctx, "xmpeer", "<b>xdmtwo</b>", "https://peer.example", g_xdm2_dsrc, g_xdm2_osrc,
                               0);
    }
}

/* The rows of the `xdmulti` document. */
static void probes_xdmulti(const char *js, Probe *tab, int *n) {
    /* Two deliveries, one handler: the first's pinned arm opens the state the second's sink is behind, and the
       second delivery's bytes must arrive at that sink as attacker input of their own. */
    const char *xdm_set_why = NULL;
 int xdm_set = 1;
    fold_row(&xdm_set, &xdm_set_why, param_value_is(js, "/api/xdmset", "v", "xdmSet"),
             "NOT REACHED: the first delivery's `e.data === 'xdmstep'` arm never ran, so the routed posts were "
             "not delivered or arrived concrete");
    const char *xdm_second_why = NULL;
 int xdm_second = 1;
    fold_row(&xdm_second, &xdm_second_why, param_value_is(js, "/api/xdmsecond", "v", "xdmSecond"),
             "NOT REACHED: no timeline that set `_xdmOk` received the second delivery");
    const char *xdm_sink_why = NULL;
 int xdm_sink = 1;
    {
        size_t span;
        fold_row(&xdm_sink, &xdm_sink_why, *g_xdm2_dsrc && s_record(js, "innerHTML", g_xdm2_dsrc, &span) != NULL,
                 "the second delivery reached the markup sink and no @S record names its data source there: its "
                 "`e.data` read back the first delivery's pinned bytes, so one message's pin decided another's "
                 "input");
    }
    const char *xdm_own_why = NULL;
 int xdm_own = 1;
    fold_row(&xdm_own, &xdm_own_why, param_value_count_of(js, "/api/xdmsecond", "d", "xdmstep") == 0,
             "the second delivery's `e.data` read as `xdmstep`, the value the FIRST delivery's equality pinned: "
             "two messages shared one source identity, so one message's pin decided another's input");
    const Probe rows[] = {
        { "xdm-set", xdm_set, "/api/xdmset", SESS_EXPLORE, xdm_set_why },
        { "xdm-second", xdm_second, "/api/xdmsecond", SESS_EXPLORE, xdm_second_why, .gate = "xdm-set" },
        { "xdm-sink", xdm_sink, "_xdmSinkEl.innerHTML", SESS_EXPLORE, xdm_sink_why, .gate = "xdm-second" },
        { "xdm-own", xdm_own, "_xdmSinkEl", SESS_EXPLORE, xdm_own_why, .reach = "xdm-second" },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_xdmulti);
TF_HOST(xdmulti, .docs = TF_HOST_DOCS("xdmulti"), .asked = xdmulti_asked, .consult = xdmulti_consult);
