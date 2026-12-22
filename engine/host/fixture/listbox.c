#include "test_forced_rows.h"

/* The rows of the `listbox` document (fixture/listbox.h): each group states how many values agreed with Chrome for
   Testing 159.0.8154.112. */
static void probes_listbox(const char *js, Probe *tab, int *n) {
    static const struct { const char *row, *addr, *want, *why; } R[] = {
        { "listbox-size", "/api/lb/size", "OK5", "a list box's boxes or colors are not Chrome's" },
        { "listbox-style", "/api/lb/style", "OK6", "a list box's boxes or colors are not Chrome's" },
        { "listbox-items", "/api/lb/items", "OK4", "a list box's boxes or colors are not Chrome's" },
        { "listbox-drop", "/api/lb/drop", "OK2", "a list box's boxes or colors are not Chrome's" },
        { "listbox-look", "/api/lb/look", "OK5", "a list box's boxes or colors are not Chrome's" },
        { "listbox-parse", "/api/lb/parse", "OK18", "a list box's boxes or colors are not Chrome's" },
        { "listbox-fork-size", "/api/lbFork/size", "40", "the arm that sets the display size" },
        { "listbox-fork-item", "/api/lbFork/item", "126", "the arm that makes an option taller" },
    };
    Probe rows[COUNTOF(R)];
    char quoted[64];
    unsigned i;

    for (i = 0; i < COUNTOF(R); i++) {
        const char *w = NULL;
        int t = 1;

        snprintf(quoted, sizeof quoted, "\"%s\"", R[i].addr);
        fold_row(&t, &w, !!strstr(js, quoted), "NOT REACHED: there is no record of the row's address");
        /* A row of the fork is an arm's own. */
        fold_row(&t, &w, strstr(R[i].addr, "/api/lbFork/") ? param_value_is(js, R[i].addr, "v", R[i].want)
                         : param_unforced_is(js, R[i].addr, "v", R[i].want), R[i].why);
        rows[i] = (Probe){ R[i].row, t, i < COUNTOF(R) - 2 ? "/api/lb/" : "/api/lbFork/", SESS_EXPLORE, w };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_listbox);
