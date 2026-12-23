#include "test_forced_rows.h"

/* The rows of the `fontstyle` document (fixture/fontstyle.h), one a statement of the page's. */
static void probes_fontstyle(const char *js, Probe *tab, int *n) {
    static const char *const R[][2] = {
        { "width", "italic%20128%7Citalic%20128%7Citalic%20128%7Citalic%20128%7Citalic%20128%7Citalic%20128%7Cnormal"
          "%20134%7Cnormal%20193%7Citalic%20158%7Citalic%20103%7Citalic%20101" },
        { "canvas", "127.7%7C151.2%7C192.7%7C158.3" },
        { "lean", "000000%7C000000%7Cffffff%7C000000%7C000000%7C000000%7C000000%7Cffffff%7C000000%7C000000%7Cffffff"
          "%7C000000%7C000000%7C000000%7C000000%7C000000%7Cffffff%7C000000%7C000000%7C000000%7C000000%7Cfff"
          "fff%7C000000%7C000000%7Cffffff%7C000000%7C000000%7Cffffff%7C000000%7C000000%7C000000%7C000000%7C"
          "000000%7C000000%7C000000%7C000000%7C000000%7C000000%7C000000%7Cffffff%7C000000%7C000000%7Cffffff"
          "%7C000000%7C000000%7C000000%7C000000%7C000000%7Cffffff%7C000000%7C000000%7C000000%7C000000%7C000"
          "000%7C000000%7C000000%7C000000%7Cffffff%7C000000%7C000000%7Cffffff%7C000000%7C000000%7Cffffff" },
    };
    static char name[COUNTOF(R)][24], addr[COUNTOF(R)][24];
    Probe rows[COUNTOF(R)];

    for (size_t i = 0; i < COUNTOF(R); i++) {
        const char *w = NULL;
        int t = 1;

        snprintf(name[i], sizeof name[i], "font-style-%s", R[i][0]);
        snprintf(addr[i], sizeof addr[i], "/api/fst/%s", R[i][0]);
        fold_row(&t, &w, param_value_only_undriven(js, addr[i], "v", R[i][1]), "an italic face or a synthetic slant is not Chrome's");
        rows[i] = (Probe){ name[i], t, "/api/fst/", SESS_EXPLORE, w };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_fontstyle);
