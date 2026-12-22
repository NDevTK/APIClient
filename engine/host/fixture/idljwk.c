#include "test_forced_rows.h"

/* The row of the `idljwk` document (fixture/idljwk.h). */
static void probes_idljwk(const char *js, Probe *tab, int *n) {
    const char *jwk_why = NULL; int jwk_tt = 1;

    FORK_ROW(js, &jwk_tt, &jwk_why, "/api/iu-jwk", "r",
             "importKey's (BufferSource or JsonWebKey) over a member of a reply: a dictionary whose key importKey "
             "refuses, and a primitive the union refuses", "DataError", "TypeError");
    const Probe rows[] = {
        { "idljwk-jwk", jwk_tt, "/api/iu-jwk", SESS_EXPLORE, jwk_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_idljwk);
