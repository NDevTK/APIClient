#include "test_forced_rows.h"

/* The rows of the `pmxfer` document (fixture/pmxfer.h): a reply's member posted as the transfer list reaches
   Chrome's three outcomes on each road, so Web IDL's sequence<object> over unknown input is converted in every
   world rather than crossed. A row's key is its road's own statement. */
static void probes_pmxfer(const char *js, Probe *tab, int *n) {
#define PMXFER_OUT(road, out) \
    { "\"" road out "\"", "there is no /api/pmx record with r=" road out ": the " road " road's transfer list " \
      "over a reply's member did not reach Chrome's " out }
#define PMXFER_ROAD(road, key) \
    { "pmxfer-" road, key, { PMXFER_OUT(road, "DataCloneError"), PMXFER_OUT(road, "TypeError"), \
                             PMXFER_OUT(road, "ok") } }
    static const struct { const char *row, *key; struct { const char *value, *why; } out[3]; } R[] = {
        PMXFER_ROAD("opt", "c.port1.postMessage('m', { transfer: u.t })"),
        PMXFER_ROAD("seq", "c.port1.postMessage('m', u.t)"),
        PMXFER_ROAD("win", "window.postMessage('m', { targetOrigin: '*', transfer: u.t })"),
    };
#undef PMXFER_ROAD
#undef PMXFER_OUT
    Probe rows[COUNTOF(R)];

    for (size_t i = 0; i < COUNTOF(R); i++) {
        const char *why = NULL; int tt = 1;

        for (int k = 0; k < 3; k++) fold_row(&tt, &why, !!strstr(js, R[i].out[k].value), R[i].out[k].why);
        rows[i] = (Probe){ R[i].row, tt, R[i].key, SESS_EXPLORE, why };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_pmxfer);
