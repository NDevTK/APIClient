#include "test_forced_rows.h"

/* The rows of the `containertransition` document (fixture/containertransition.h), one a statement of the page's. */
static void probes_containertransition(const char *js, Probe *tab, int *n) {
    static const char *const R[][2] = {
        { "a", "x%3Drgb(255%2C%200%2C%200)%20%7Cy%3D10px%20%7Cw%3D0.5%20%7Cx%20wide%3Drgb(255%2C%200%2C%200)%20c"
          "olor%3Argb(255%2C%200%2C%200)%3Ergb(0%2C%200%2C%20255)%2Cmargin-left%3A0px%3E20px%7Cmargin%3D0px"
          "%20color%3Argb(255%2C%200%2C%200)%3Ergb(0%2C%200%2C%20255)%2Cmargin-left%3A0px%3E20px%7Cy%20wide"
          "%3D10px%20width%3A10px%3E20px%7Cy%20with%20bar%3D10px%20width%3A10px%3E20px%7Cw%20beside%20bar%3"
          "D0.5%20%7Cx%20narrow%3Drgb(255%2C%200%2C%200)%20" },
        { "n", "x%3Drgb(0%2C%200%2C%20255)%20%7Cy%3D30px%20%7Cx%20half%3Drgb(0%2C%200%2C%20255)%20%7Cy%20half%3D"
          "30px%20width%3A30px%3E15px%7Cx%20small%3Drgb(0%2C%200%2C%20255)%20color%3Argb(0%2C%200%2C%20255)"
          "%3Ergb(255%2C%200%2C%200)%2Cmargin-left%3A20px%3E0px%7Cy%20small%3D30px%20width%3A30px%3E5px%7Cy"
          "%20outer%3D30px%20width%3A30px%3E10px" },
        { "t", "y%3D10px%20%7Cc%20moves%3D100px%20width%3A100px%3E200px%7Cx%20still%3Drgb(255%2C%200%2C%200)%20%"
          "7Cy%20still%3D10px%20" },
        { "q", "13px%2C90px%2C0.5%2C89%7C11.125px%2C90px%2C1%2C89%7C11.125px%2C7.5px%2C1%2C89%7C13px%2C5.5px%2C0"
          ".5%2C89" },
        { "f", "x%20color%7Cx%20margin-left" },
    };
    static char name[COUNTOF(R)][32], addr[COUNTOF(R)][32], msg[COUNTOF(R)][800], got[700];
    Probe rows[COUNTOF(R)];

    for (size_t i = 0; i < COUNTOF(R); i++) {
        const char *w = NULL;
        int t = 1;

        snprintf(name[i], sizeof name[i], "containertransition-%s", R[i][0]);
        snprintf(addr[i], sizeof addr[i], "/api/ct/%s", R[i][0]);
        if (!param_value_only_undriven(js, addr[i], "v", R[i][1])) {
            param_undriven_values(js, addr[i], "v", got, sizeof got);
            snprintf(msg[i], sizeof msg[i], "is not Chrome's: `%s`", got);
            fold_row(&t, &w, 0, msg[i]);
        }
        rows[i] = (Probe){ name[i], t, "/api/ct/", SESS_EXPLORE, w };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_containertransition);
