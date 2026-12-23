#include "test_forced_rows.h"

/* The rows of the `cellalign` document (fixture/cellalign.h), one a statement of the page's. */
static void probes_cellalign(const char *js, Probe *tab, int *n) {
    static const char *const R[][2] = {
        { "place", "41%2016%2013%20-2%7C34%206%7C60%2019%20-1%2039%20-1%7C46%2012%7C44%2011%7C40%20-2%2016%2016%7C40"
          "%209%7C50%2013%7C60%209%2029%7C51%2015%2015%7C20%20-1%20-1%7C90" },
        { "size", "TD10x44%7CCOLGROUP87x51%7CCOL77x51%7CCOL10x51%7CTBODY87x51%7CCOLGROUP60x20%7CTBODY70x20%7CCOLGRO"
          "UP24x82%7CCOL10x82%7CCOL10x82%7CTBODY24x82" },
    };
    static char name[COUNTOF(R)][24], addr[COUNTOF(R)][24];
    Probe rows[COUNTOF(R)];

    for (size_t i = 0; i < COUNTOF(R); i++) {
        const char *w = NULL;
        int t = 1;

        snprintf(name[i], sizeof name[i], "cal-%s", R[i][0]);
        snprintf(addr[i], sizeof addr[i], "/api/cal/%s", R[i][0]);
        fold_row(&t, &w, param_value_only_undriven(js, addr[i], "v", R[i][1]), "where a table cell's content stands, or a table box's size, is not Chrome's");
        rows[i] = (Probe){ name[i], t, "/api/cal/", SESS_EXPLORE, w };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_cellalign);
