#include "test_forced_rows.h"

/* The rows of the `validity` document (fixture/validity.h): what Chrome for Testing 159.0.8154.112 sends, a group
   stating how many controls agreed with it. */
static void probes_validity(const char *js, Probe *tab, int *n) {
    static const struct { const char *row, *addr, *want, *why; } R[] = {
        { "validity-states", "/api/vm/states", "OK25", "HTML §4.10.21.3's members over a control" },
        { "validity-email", "/api/vm/email", "OK11", "HTML §4.10.21.3's members over a control" },
        { "validity-dates", "/api/vm/dates", "OK10", "HTML §4.10.21.3's members over a control" },
        { "validity-custom", "/api/vm/custom", "OK6", "HTML §4.10.21.3's members over a control" },
        { "validity-form", "/api/vm/form", "false_body_false_a_4_selecttruefalse_truetrue",
          "a form's checkValidity() and reportValidity()" },
        { "validity-canceled", "/api/vm/canceled", "b", "a canceled invalid event leaves the focus alone" },
        { "validity-fork-valid", "/api/vmFork/valid", "true", "the arm where the unknown value is not empty" },
        { "validity-fork-missing", "/api/vmFork/missing", "27false", "the arm where the unknown value is empty" },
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
        fold_row(&t, &w, strstr(R[i].addr, "/api/vmFork/") ? param_value_is(js, R[i].addr, "v", R[i].want)
                         : param_unforced_is(js, R[i].addr, "v", R[i].want), R[i].why);
        rows[i] = (Probe){ R[i].row, t, i < 4 ? "/api/vm/" : R[i].addr, SESS_EXPLORE, w };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_validity);
