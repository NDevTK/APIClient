#include "test_forced_rows.h"

/* The rows of the `gridlisting` document (fixture/gridlisting.h), one a statement of the page's. */
static void probes_gridlisting(const char *js, Probe *tab, int *n) {
    static const char *const R[][2] = {
        { "a", "50px%2050px%200px%200px%200px%200px%7C20px%2020px" },
        { "b", "%5Ba%5D%20100px%20%5Bb%5D%20100px%20100px%7C10px%200px%2010px" },
        { "c", "300px%7C10px" },
        { "d", "none%7Cnone" },
        { "e", "1fr%202fr%7Cnone" },
        { "f", "1fr%20minmax(0px%2C%2032px)%7Cnone" },
        { "h", "640px%20640px%7C10px" },
        { "i", "33px%200px%200px%7C10px" },
        { "j", "40px%20130px%20130px%7C10px" },
        { "k", "100px%20100px%20100px%20%5Bz%5D%7C55px" },
        { "l", "none%7Cnone" },
        { "m", "%5Bp%20q%5D%2010px%20%5Bp%5D%2020px%20%5Bq%20p%5D%7Cnone" },
        { "n", "2%7C5%25%7C300px" },
        { "o", "repeat(2%2C%20%5Ba%5D%2018px)%20fit-content(10%25)%20%5Bb%5D%7Cminmax(16px%2C%2032px)%205px" },
    };
    static char name[COUNTOF(R)][32], addr[COUNTOF(R)][32];
    Probe rows[COUNTOF(R)];

    for (size_t i = 0; i < COUNTOF(R); i++) {
        const char *w = NULL;
        int t = 1;

        snprintf(name[i], sizeof name[i], "gridlisting-%s", R[i][0]);
        snprintf(addr[i], sizeof addr[i], "/api/gls/%s", R[i][0]);
        fold_row(&t, &w, param_value_only_undriven(js, addr[i], "v", R[i][1]), "the row's value is Chrome's");
        rows[i] = (Probe){ name[i], t, "/api/gls/", SESS_EXPLORE, w };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_gridlisting);
