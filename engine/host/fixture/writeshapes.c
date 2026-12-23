#include "test_forced_rows.h"

/* The rows of the `writeshapes` and `writeshapesdom` documents (fixture/writeshapes.h): each arm ends with a request
   that names every state it read wrong, and `held` where there is none. */
#define WS_QUIET_WHY "the page's own run, which wrote nothing, read another world's write, or never ended (its request names the state)"
#define WS_WROTE_WHY "the world that wrote lost a write of its own, or never ended (its request names the state)"
#define WS_MADE_WHY  "a state could not be made at all (the request names it)"

static void probes_writeshapes(const char *js, Probe *tab, int *n) {
    const char *why[6] = { NULL };
    int tt[6] = { 1, 1, 1, 1, 1, 1 };

    fold_row(&tt[0], &why[0], !!strstr(js, "\"/api/writeshapes/quiet/held\"") &&
             !strstr(js, "/api/writeshapes/quiet/wrong"), WS_QUIET_WHY);
    fold_row(&tt[1], &why[1], !!strstr(js, "\"/api/writeshapes/write/held\"") &&
             !strstr(js, "/api/writeshapes/write/wrong"), WS_WROTE_WHY);
    fold_row(&tt[2], &why[2], !strstr(js, "/api/writeshapes/absent"), WS_MADE_WHY);
    fold_row(&tt[3], &why[3], !!strstr(js, "\"/api/writeshapesdom/quiet/held\"") &&
             !strstr(js, "/api/writeshapesdom/quiet/wrong"), WS_QUIET_WHY);
    fold_row(&tt[4], &why[4], !!strstr(js, "\"/api/writeshapesdom/write/held\"") &&
             !strstr(js, "/api/writeshapesdom/write/wrong"), WS_WROTE_WHY);
    fold_row(&tt[5], &why[5], !strstr(js, "/api/writeshapesdom/absent"), WS_MADE_WHY);
    const Probe rows[] = {
        { "write-shapes-quiet", tt[0], "/api/writeshapes/", SESS_EXPLORE, why[0] },
        { "write-shapes-wrote", tt[1], "/api/writeshapes/", SESS_EXPLORE, why[1] },
        { "write-shapes-made", tt[2], "/api/writeshapes/", SESS_EXPLORE, why[2] },
        { "write-shapes-dom-quiet", tt[3], "/api/writeshapesdom/", SESS_EXPLORE, why[3] },
        { "write-shapes-dom-wrote", tt[4], "/api/writeshapesdom/", SESS_EXPLORE, why[4] },
        { "write-shapes-dom-made", tt[5], "/api/writeshapesdom/", SESS_EXPLORE, why[5] },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_writeshapes);
