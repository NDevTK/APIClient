#include "test_forced_rows.h"

/* The rows of the `flowhints` document (fixture/flowhints.h): every case agrees but the control. */
static void probes_flowhints(const char *js, Probe *tab, int *n) {
    static const struct { const char *path, *ok, *row; } WANT[] = {
        { "/api/hint/f1", "38", "flowhints-f1" },
        { "/api/hint/f2", "38", "flowhints-f2" },
        { "/api/hint/f3", "36", "flowhints-f3" },
        { "/api/hint/place", "23", "flowhints-place" },
    };

    for (size_t i = 0; i < COUNTOF(WANT); i++) {
        const char *why = NULL;
        int tt = 1;

        fold_row(&tt, &why, param_value_only_undriven(js, WANT[i].path, "ok", WANT[i].ok),
                 "NOT REACHED, or fewer cases agree with Chrome; `bad` names the others");
        fold_row(&tt, &why, param_value_only_undriven(js, WANT[i].path, "bad", "control%20is%20wrong"),
                 "a case differs from Chrome's, or the control was not seen");
        const Probe rows[] = { { WANT[i].row, tt, WANT[i].path, SESS_EXPLORE, why } };
        probes_append(tab, n, rows, (int)COUNTOF(rows));
    }
}

TF_ROWS(probes_flowhints);
