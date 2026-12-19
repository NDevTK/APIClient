#include "test_forced_rows.h"

/* The rows of the `portmove` document (fixture/portmove.h): a channel's other end receives, in Chrome's order,
   what was posted across a MessagePort's transfer. A row's value is the case's Chrome 155 report. */
static void probes_portmove(const char *js, Probe *tab, int *n) {
    static const struct { const char *row, *value, *why; } R[] = {
        { "portmove-kept", "kept-before.transit.after",
          "the kept end's message posted between the transfer and the receive did not reach the port that arrived" },
        { "portmove-both", "both-1.2.3",
          "with both ends transferred, the port that arrived second did not receive the first one's messages" },
        { "portmove-first", "first-fromNew1",
          "a message posted to an end still in flight did not move with that end's holder" },
        { "portmove-close", "close-afterClose.later",
          "close() on a transferred port disentangled the channel the port that arrived holds" },
        { "portmove-out", "out-First.Second.Third.Fourth",
          "a port transferred twice did not deliver its outgoing messages in order" },
    };
    Probe rows[COUNTOF(R)];

    for (size_t i = 0; i < COUNTOF(R); i++) {
        const char *why = NULL; int tt = 1;

        fold_row(&tt, &why, param_value_is(js, "/api/portmove", "v", R[i].value), R[i].why);
        rows[i] = (Probe){ R[i].row, tt, "/api/portmove", SESS_EXPLORE, why };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_portmove);
