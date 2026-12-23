#include "test_forced_rows.h"

/* The rows of the `gridtight` document (fixture/gridtight.h), one a statement of the page's. */
static void probes_gridtight(const char *js, Probe *tab, int *n) {
    static const char *const R[][2] = {
        { "0", "minmax(0px%2C%203fr)%20minmax(0px%2C%202fr)%7C180px%20120px" },
        { "1", "var(--a%5C%2Fb)%7C180px%20120px" },
        { "2", "repeat(2%2C%20minmax(0px%2C%201fr))%2060px%7C120px%20120px%2060px" },
        { "3", "%5Ba%5D%20100px%20%5Bb%20c%5D%201fr%20%5Bd%5D%7C%5Ba%5D%20100px%20%5Bb%20c%5D%20200px%20%5Bd%5D" },
        { "4", "%7Cnone" },
        { "5", "fit-content(50px)%20calc(30px)%201fr%7C0px%2030px%20270px" },
        { "6", "repeat(2%2C%20%5Bx%5D%2010px%20%5By%5D%2020px)%7C%5Bx%5D%2010px%20%5By%5D%2020px%20%5Bx%5D%2010p"
          "x%20%5By%5D%2020px" },
        { "t0", "0px%200px%7C50px%2050px%7Cnone" },
        { "t1", "20px%2030px%7C40px%20%5Bz%5D%20260px%7C%22a%20b%22%20%22c%20d%22" },
    };
    static char name[COUNTOF(R)][32], addr[COUNTOF(R)][32];
    Probe rows[COUNTOF(R)];

    for (size_t i = 0; i < COUNTOF(R); i++) {
        const char *w = NULL;
        int t = 1;

        snprintf(name[i], sizeof name[i], "gridtight-%s", R[i][0]);
        snprintf(addr[i], sizeof addr[i], "/api/gti/%s", R[i][0]);
        fold_row(&t, &w, param_value_only_undriven(js, addr[i], "v", R[i][1]), "a track list written with no spaces is not Chrome's");
        rows[i] = (Probe){ name[i], t, "/api/gti/", SESS_EXPLORE, w };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_gridtight);
