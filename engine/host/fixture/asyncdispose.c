#include "test_forced_rows.h"

/* The rows of the `asyncdispose` document (fixture/asyncdispose.h). */
static void probes_asyncdispose(const char *js, Probe *tab, int *n) {
    int td_reach = param_value_only_all(js, "/api/tdreach", "d", "ok");
    int td_plain = param_value_only_all(js, "/api/tdplain", "d", "ok");
    int td_acc = param_value_only_all(js, "/api/tdacc", "d", "ok");
    int td_prev = param_value_only_all(js, "/api/tdprev", "d", "rej");
    const Probe rows[] = {
        { "td-reach", td_reach, "Symbol.asyncDispose", SESS_EXPLORE },
        { "td-plain", td_plain, "Symbol.asyncDispose", SESS_EXPLORE },
        { "td-accessor", td_acc, "Object.defineProperty(_tdT", SESS_EXPLORE },
        { "td-preverr", td_prev, "tdboom", SESS_EXPLORE },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_asyncdispose);
