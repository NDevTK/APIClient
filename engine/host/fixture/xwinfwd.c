#include "test_forced_rows.h"

/* The rows of the `xwinfwd` document (fixture/xwinfwd.h): an attacker's message to A, forwarded by A to its
   same-origin frame B, reaches B's markup; the PoC states the chain back to the attacker's delivery to A. Only B
   writes markup, so any innerHTML record is B's write; its source is whatever identity the forwarded value
   kept. */
static void probes_xwinfwd(const char *js, Probe *tab, int *n) {
    char src[1024] = "";
    static const char *const needles[] = { "\"handler\":\"xwARecv\"", "\"originOwned\":\"attacker-site\"" };
    int has = s_rooted_source(js, "innerHTML", "message.data", src, sizeof src);
    const char *xr_why = NULL, *xa_why = NULL, *xb_why = NULL, *xk_why = NULL, *xp_why = NULL;
    int xr_tt = 1, xa_tt = 1, xb_tt = 1, xk_tt = 1, xp_tt = 1;
    fold_row(&xr_tt, &xr_why, !!strstr(js, "\"https://x.test/api/xw-b-ready\""),
             "NOT REACHED: there is no /api/xw-b-ready record, so the srcdoc frame's script never ran");
    fold_row(&xa_tt, &xa_why, !!strstr(js, "\"/api/xw-a-recv\""),
             "NOT REACHED: there is no /api/xw-a-recv record, so no message whose data is a String reached "
             "xwARecv");
    fold_row(&xb_tt, &xb_why, !!strstr(js, "\"https://x.test/api/xw-b-recv\""),
             "NOT REACHED: there is no /api/xw-b-recv record, so A's forwarded message never reached xwBRecv "
             "past its origin check");
    fold_row(&xk_tt, &xk_why, has,
             "NOT REACHED: no innerHTML @S record's source is rooted in message data, so B's write of the "
             "forwarded data was never searched");
    fold_row(&xp_tt, &xp_why, s_fired_stating(js, "innerHTML", needles, 2, NULL, NULL),
             "no fired innerHTML PoC names the attacker's message to A (xwARecv) from an origin the attacker "
             "owns, so B's write states no chain back to an attacker source");
    const Probe rows[] = {
        { "xw-frame-ran", xr_tt, "xwARecv", SESS_EXPLORE, xr_why },
        { "xw-a-recv", xa_tt, "xwARecv", SESS_EXPLORE, xa_why },
        { "xw-b-recv", xb_tt, "xwARecv", SESS_EXPLORE, xb_why, .gate = "xw-a-recv" },
        { "xw-sink", xk_tt, "xwARecv", SESS_EXPLORE, xk_why },
        { "xw-poc-chain", xp_tt, "xwARecv", SESS_EXPLORE, xp_why, .gate = "xw-sink" },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_xwinfwd);
