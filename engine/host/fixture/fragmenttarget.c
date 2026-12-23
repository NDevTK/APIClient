#include "test_forced_rows.h"

/* The rows of the `fragmenttarget` document (fixture/fragmenttarget.h), one a statement of the page's. */
static void probes_fragmenttarget(const char *js, Probe *tab, int *n) {
    static const char *const R[][2] = {
        { "navigate", "-_0_-_auto.a_1000_-_5.b_2040_b_auto.n_2080_-_auto.-_0_-_auto.a_1000_-_5.-_0_-_auto.%C3%A9_3080_-"
          "_auto.%C3%A9_3080_-_auto.-_3080_-_auto.e_3138_-_autoo.h_3138_-_autoo.x_3178_-_autoo.-_0_-_autoo."
          "-_0_-_autoo.b_2040_b_autoo.-_2040_b_autoo" },
        { "history", "s_0_-_autoo.s_0_-_autoo.s_0_-_autoo.a_1000_-_5o.0.b.1.b_b_autoo.a_b_5o.a_b_5o.b_b_autoo.b_b_auto"
          "o.s_b_autoo" },
    };
    static char name[COUNTOF(R)][24], addr[COUNTOF(R)][24];
    Probe rows[COUNTOF(R)];

    for (size_t i = 0; i < COUNTOF(R); i++) {
        const char *w = NULL;
        int t = 1;

        snprintf(name[i], sizeof name[i], "fragt-%s", R[i][0]);
        snprintf(addr[i], sizeof addr[i], "/api/fragt/%s", R[i][0]);
        fold_row(&t, &w, param_value_only_undriven(js, addr[i], "v", R[i][1]), "the fragment's target, scroll or focus is not Chrome's");
        rows[i] = (Probe){ name[i], t, "/api/fragt/", SESS_EXPLORE, w };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_fragmenttarget);
