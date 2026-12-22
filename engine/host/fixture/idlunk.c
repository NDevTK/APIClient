#include "test_forced_rows.h"

/* The rows of the `idlunk` document (fixture/idlunk.h). */
static void probes_idlunk(const char *js, Probe *tab, int *n) {
    const char *jwk_why = NULL; int jwk_tt = 1;

    FORK_ROW(js, &jwk_tt, &jwk_why, "/api/iu-jwk", "r",
             "importKey's (BufferSource or JsonWebKey) over a member of a reply: a dictionary whose key importKey "
             "refuses, and a primitive the union refuses", "DataError", "TypeError");
    const char *ret_why = NULL; int ret_tt = 1;

    FORK_ROW(js, &ret_tt, &ret_why, "/api/iu-ret", "d",
             "event.returnValue set to an unknown: a falsy one cancels and a truthy one does not", "false", "true");
    const char *done_why = NULL; int done_tt = 1;

    FORK_ROW(js, &done_tt, &done_why, "/api/iu-done", "n",
             "a sequence whose iterator result has an unknown `done`: it ends, or gives its element", "0", "1");
    static const struct { const char *row, *at, *grade, *needle, *why; } R[] = {
        { "idlunk-ws", "wss://x.test/iu-ws", NULL, NULL,
          "new WebSocket(url, [rec.proto]) recorded no handshake" },
        { "idlunk-blob", "/api/iu-blob", "derived", "\"validValues\":[\"hello\"]",
          "File API §3.1: the text of a Blob built from an unknown part is not that part" },
        { "idlunk-post", "/api/iu-post", "derived", ".JSON.parse().text",
          "Fetch §5.2: the body taken from a Blob holding an unknown part does not state that part" },
        { "idlunk-mo", "/api/iu-mo", NULL, "title",
          "DOM §4.3.2: an observer filtered by an unknown name did not hear the attribute its example names" },
    };
    for (int i = 0; i < (int)COUNTOF(R); i++) {
        const char *why = NULL; int tt = 1;
        fold_row(&tt, &why, strstr(js, R[i].at) != NULL, R[i].needle ? "NOT REACHED: the request was not recorded"
                                                                     : R[i].why);
        if (R[i].needle)
            fold_row(&tt, &why, R[i].grade ? emitted_record_graded_has(js, R[i].at, R[i].grade, R[i].needle)
                                           : emitted_record_has(js, R[i].at, R[i].needle), R[i].why);
        const Probe row[] = { { R[i].row, tt, R[i].at, SESS_EXPLORE, why } };
        probes_append(tab, n, row, 1);
    }
    const Probe rows[] = {
        { "idlunk-jwk", jwk_tt, "/api/iu-jwk", SESS_EXPLORE, jwk_why },
        { "idlunk-done", done_tt, "/api/iu-done", SESS_EXPLORE, done_why },
        { "idlunk-ret", ret_tt, "/api/iu-ret", SESS_EXPLORE, ret_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_idlunk);
