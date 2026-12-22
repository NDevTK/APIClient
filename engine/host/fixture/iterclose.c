#include "test_forced_rows.h"

/* The rows of the `iterclose` document (fixture/iterclose.h): each close's two arms, each with the arm it took. */
static void probes_iterclose(const char *js, Probe *tab, int *n) {
    static const struct { const char *name, *url; } CLOSE[4] = {
        { "iterclose-break", "/api/ic/break" },
        { "iterclose-throw", "/api/ic/throw" },
        { "iterclose-map", "/api/ic/map" },
        { "iterclose-take", "/api/ic/take" },
    };
    Probe rows[4];

    for (int i = 0; i < 4; i++) {
        const char *why = NULL; int tt = 1;

        FORK_ROW(js, &tt, &why, CLOSE[i].url, "arm", "the arm its `return` method took", "long", "short");
        rows[i] = (Probe){ CLOSE[i].name, tt, "this.arm = ", SESS_EXPLORE, why };
    }
    probes_append(tab, n, rows, 4);
}

TF_ROWS(probes_iterclose);
