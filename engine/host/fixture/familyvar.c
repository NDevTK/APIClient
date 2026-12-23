#include "test_forced_rows.h"

/* The rows of the `familyvar` document (fixture/familyvar.h), one a statement of the page's. */
static void probes_familyvar(const char *js, Probe *tab, int *n) {
    static const char *const R[][2] = {
        { "family", "Arial%2C%20%22Segoe%20UI%22%2C%20sans-serif%2016px%20normal%7CArial%2016px%20normal%7C-apple-sys"
          "tem%2016px%20normal%7C%22x%20y%22%2C%20Arial%2016px%20normal%7CArial%2C%20%22Segoe%20UI%22%2C%20"
          "sans-serif%2016px%2024px%7Cserif%2016px%20normal%7C%22Times%20New%20Roman%22%2016px%20normal%7CA"
          "rial%2016px%20normal" },
        { "text", "%22Segoe%20UI%22%7C%22Segoe%20UI%22%7CArial%7C%22sans-serif%22%7C%22a%20%20b%22%7C%22a%20b%22%7C"
          "system-ui%7C%22inherit%22%7Csans-serif%2C%20x%7Cvar(--b)%7CA%2Cvar(%20--b%20%2C%20c)%7Cvar(--b%7"
          "C%7C%7C%7Cvar(--b%2C)true" },
    };
    static char name[COUNTOF(R)][24], addr[COUNTOF(R)][24];
    Probe rows[COUNTOF(R)];

    for (size_t i = 0; i < COUNTOF(R); i++) {
        const char *w = NULL;
        int t = 1;

        snprintf(name[i], sizeof name[i], "famvar-%s", R[i][0]);
        snprintf(addr[i], sizeof addr[i], "/api/famvar/%s", R[i][0]);
        fold_row(&t, &w, param_value_only_undriven(js, addr[i], "v", R[i][1]), "a font family from a custom property is not Chrome's");
        rows[i] = (Probe){ name[i], t, "/api/famvar/", SESS_EXPLORE, w };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_familyvar);
