#include "test_forced_rows.h"

/* The rows of the `nameinner` document (fixture/nameinner.h). */
static void probes_nameinner(const char *js, Probe *tab, int *n) {
    static const struct { const char *row, *addr, *key, *want, *why; } R[] = {
        { "name-inner-own", "/api/niOwn", NULL, "true.object.undefined",
          "an id and a name written on an inserted subtree's descendants did not answer by their new values" },
        { "name-inner-rename", "/api/niFork/far", "/api/niFork/", "false.true",
          "the arm that renames the element still answers the old id" },
        { "name-inner-remove", "/api/niFork/out", "/api/niFork/", "false.false.undefined",
          "the arm that removes the subtree still answers its names" },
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
        fold_row(&t, &w, R[i].key ? param_value_is(js, R[i].addr, "v", R[i].want)
                         : param_unforced_is(js, R[i].addr, "v", R[i].want), R[i].why);
        rows[i] = (Probe){ R[i].row, t, R[i].key ? R[i].key : R[i].addr, SESS_EXPLORE, w };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_nameinner);
