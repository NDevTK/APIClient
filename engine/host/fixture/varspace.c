#include "test_forced_rows.h"

/* The rows of the `varspace` document (fixture/varspace.h), one a statement of the page's. */
static void probes_varspace(const char *js, Probe *tab, int *n) {
    static const char *const R[][2] = {
        { "0", "tabular-nums" },
        { "1", "tabular-nums%20ordinal%20slashed-zero" },
        { "2", "normal" },
        { "3", "normal" },
        { "4", "no-common-ligatures" },
        { "5", "jis78%20ruby" },
        { "6", "normal" },
        { "7", "block" },
        { "8", "10px" },
        { "9", "rgb(255%2C%200%2C%200)" },
        { "10", "700" },
        { "11", "3" },
        { "12", "auto" },
        { "13", "0.5" },
        { "14", "24px" },
        { "15", "%22a%22%20%22b%22" },
        { "16", "disc" },
        { "17", "%22Foo%20Bar%22%2C%20serif" },
        { "18", "transform" },
        { "19", "matrix(2%2C%200%2C%200%2C%202%2C%201%2C%200)" },
        { "20", "blur(1px)" },
        { "21", "rgba(0%2C%200%2C%200%2C%200)%200px%200px%200px%200px%2C%20rgba(0%2C%200%2C%200%2C%200)%200px%200"
          "px%200px%200px%2C%20rgb(255%2C%200%2C%200)%200px%201px%200px%200px" },
        { "22", "normal" },
        { "23", "ellipsis" },
        { "24", "pan-y" },
        { "25", "safe%20center" },
        { "26", "%22ab%22" },
        { "27", "a%202%20b%200" },
        { "28", "opacity%2C%20color" },
        { "29", "none" },
        { "30", "underline%20overline" },
        { "31", "paint" },
        { "32", "%22abcd%22" },
        { "33", "1px%202px" },
        { "34", "1%20%2F%202" },
        { "35", "3" },
        { "36", "2" },
        { "37", "1px%2C%202px" },
        { "38", "3" },
        { "39", "400" },
        { "bad0", "unset" },
        { "bad1", "unset" },
        { "bad2", "unset" },
        { "bad3", "unset" },
        { "bad4", "unset" },
        { "bad5", "unset" },
        { "bad6", "unset" },
        { "bad7", "unset" },
        { "bad8", "unset" },
        { "bad9", "unset" },
        { "bad10", "unset" },
        { "bad11", "unset" },
        { "bad12", "unset" },
        { "bad13", "unset" },
        { "bad14", "unset" },
        { "bad15", "unset" },
        { "bad16", "unset" },
        { "bad17", "unset" },
        { "bad18", "unset" },
        { "bad19", "unset" },
    };
    static char name[COUNTOF(R)][32], addr[COUNTOF(R)][32];
    Probe rows[COUNTOF(R)];

    for (size_t i = 0; i < COUNTOF(R); i++) {
        const char *w = NULL;
        int t = 1;

        snprintf(name[i], sizeof name[i], "varspace-%s", R[i][0]);
        snprintf(addr[i], sizeof addr[i], "/api/vsp/%s", R[i][0]);
        fold_row(&t, &w, param_value_only_undriven(js, addr[i], "v", R[i][1]), "a substituted value computes otherwise than Chrome computes it");
        rows[i] = (Probe){ name[i], t, "/api/vsp/", SESS_EXPLORE, w };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_varspace);
