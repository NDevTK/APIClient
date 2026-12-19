#include "test_forced_rows.h"

/* The rows of the `msgchain` document: a listener behind `?mode=dev` whose sink needs three ordered messages. */
static void probes_msgchain(const char *js, Probe *tab, int *n) {
    char src[192], src2[192];
    int st = s_stage_prefix(js, "innerHTML", "message.data", src, sizeof src);
    int st2 = s_stage_prefix(js, "innerHTML", "{message.data", src2, sizeof src2);
    const char *listen_why = NULL, *init_why = NULL, *cfg_why = NULL, *go_why = NULL, *sink_why = NULL;
    const char *poc_why = NULL, *route_why = NULL;
    int listen = 1, init = 1, cfg = 1, go = 1, sink = 1, poc = 1, route = 1;

    if (st2 > st) { st = st2; snprintf(src, sizeof src, "%s", src2); }
    fold_row(&listen, &listen_why, param_value_is(js, "/api/mcgate", "v", "mcLISTEN"),
             "NOT REACHED: no flow took the arm where URLSearchParams(location.search).get('mode') is 'dev', "
             "so the listener was never registered");
    fold_row(&init, &init_why, param_value_is(js, "/api/mcstep", "v", "mcINIT"),
             "NOT REACHED: no message reached the handler's `init` arm — nothing delivered a message whose "
             "origin passes the indexOf test, whose data is an object, and whose type is 'init'");
    fold_row(&cfg, &cfg_why, param_value_is(js, "/api/mcstep", "v", "mcCFG"),
             "NOT REACHED: no flow delivered a `cfg` message after its own `init` — a second delivery in the "
             "same world, after the state the first one wrote");
    fold_row(&go, &go_why, param_value_is(js, "/api/mcstep", "v", "mcGO"),
             "NOT REACHED: no flow delivered `go` after its own `init` and `cfg`");
    fold_row(&sink, &sink_why, st >= S_SEEN,
             "NOT REACHED: the markup sink has no @S record over message data");
    fold_row(&poc, &poc_why, st == S_FIRED,
             "the markup sink's search over message data did not fire a PoC");
    fold_row(&route, &route_why, st >= S_SEEN && (s_field(js, "innerHTML", src, "\"route\":\"opener\"")),
             "the message act the search's fire ran under states no opener route — this page is served with no "
             "Cross-Origin-Opener-Policy, so an attacker that opened it holds its window");
    const Probe rows[] = {
        { "mc-listener-gated", listen, "/api/mcgate", SESS_EXPLORE, listen_why },
        { "mc-msg-init", init, "/api/mcstep", SESS_EXPLORE, init_why, .gate = "mc-listener-gated" },
        { "mc-msg-cfg", cfg, "/api/mcstep", SESS_EXPLORE, cfg_why, .gate = "mc-msg-init" },
        { "mc-msg-sequence", go, "/api/mcstep", SESS_EXPLORE, go_why, .gate = "mc-msg-cfg" },
        { "mc-msg-sink", sink, "mcEl.innerHTML", SESS_EXPLORE, sink_why },
        { "mc-msg-poc", poc, "mcEl.innerHTML", SESS_EXPLORE, poc_why, .gate = "mc-msg-sink" },
        { "mc-route-opener", route, "mcEl.innerHTML", SESS_EXPLORE, route_why, .gate = "mc-msg-sink" },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_msgchain);
