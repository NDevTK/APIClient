#include "test_forced_rows.h"

/* The rows of the `strdom` document (fixture/strdom.h): each gated request is reached, and a witness of its
   record is verified by re-running the document with a value the string domain proposed for the gate's source,
   delivered through the source's own transform, on which the page's own regexp decides the arm. */
static void probes_strdom(const char *js, Probe *tab, int *n) {
    static const char verified[] = "{\"verification\":\"verified\"";
    static const char *const at[] = { "/api/sd-user", "/api/sd-alt", "/api/sd-item", "/api/sd-admin", "/api/sd-id" };
    static const char *const reached[] = { "sd-user-reached", "sd-alt-reached", "sd-item-reached",
                                           "sd-admin-reached", "sd-id-reached" };
    static const char *const proved[] = { "sd-user-verified", "sd-alt-verified", "sd-item-verified",
                                          "sd-admin-verified", "sd-id-verified" };
    Probe rows[2 * COUNTOF(at)];

    for (size_t i = 0; i < COUNTOF(at); i++) {
        const char *rwhy = NULL, *vwhy = NULL;
        int rtt = 1, vtt = 1;
        EmittedRec r[EMITTED_REC_MAX];

        fold_row(&rtt, &rwhy, emitted_records_prefixed(js, at[i], r, EMITTED_REC_MAX) > 0,
                 "NOT REACHED: there is no record of the request the gate's true arm sends");
        fold_row(&vtt, &vwhy, sq_witness_has(js, at[i], verified, NULL),
                 "no witness of the gated request is verified: the string domain proposed no value for the gate's "
                 "source that the page's own regexp then accepted on a re-run reaching the request");
        rows[2 * i] = (Probe){ reached[i], rtt, at[i], SESS_EXPLORE, rwhy };
        rows[2 * i + 1] = (Probe){ proved[i], vtt, at[i], SESS_EXPLORE, vwhy };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_strdom);
