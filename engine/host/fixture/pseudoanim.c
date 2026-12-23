#include "test_forced_rows.h"

/* The rows of the `pseudoanim` document (fixture/pseudoanim.h), one a statement of the page's. */
static void probes_pseudoanim(const char *js, Probe *tab, int *n) {
    static const char *const R[][2] = {
        { "0", "10px%7C0.2%7C40px%7C20px" },
        { "1", "q%3A%7Cq%3A%2Cm%3A%3A%3Abefore%2Cq%3A%3A%3Aafter%7Cq%3A" },
        { "2", "0%7Cq%3A%2Cm%3A%3A%3Abefore%2Cq%3A%3A%3Aafter%2Cm%3A%3A%3Aafter" },
        { "3", "true%7C2%7Cpaused" },
        { "4", "30px" },
        { "5", "left%3A%3A%3Abefore%7Crgb(0%2C%200%2C%20255)" },
        { "6", "10px" },
        { "7", "10px%7Cblock%7Cleft%3A%3A%3Abefore%2Cw%3A%3A%3Abefore" },
        { "8", "running%7C0" },
        { "9", "0%7Cidle" },
        { "10", "0" },
        { "11", "te%7C%3A%3Abefore%7Cleft%7Ctrue%7C40px" },
        { "12", "ae%7C%3A%3Aafter%7Cm%7C0.06%7C40px" },
    };
    static char name[COUNTOF(R)][32], addr[COUNTOF(R)][32];
    Probe rows[COUNTOF(R)];

    for (size_t i = 0; i < COUNTOF(R); i++) {
        const char *w = NULL;
        int t = 1;

        snprintf(name[i], sizeof name[i], "pseudoanim-%s", R[i][0]);
        snprintf(addr[i], sizeof addr[i], "/api/psa/%s", R[i][0]);
        fold_row(&t, &w, param_value_only_undriven(js, addr[i], "v", R[i][1]), "a pseudo-element's animations are not Chrome's");
        rows[i] = (Probe){ name[i], t, "/api/psa/", SESS_EXPLORE, w };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_pseudoanim);
