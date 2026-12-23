#include "test_forced_rows.h"

/* The rows of the `embeddedhints` document (fixture/embeddedhints.h): every case agrees but the control. */
static void probes_embeddedhints(const char *js, Probe *tab, int *n) {
    static const struct { const char *path, *ok, *row; } WANT[] = {
        { "/api/hint/e1", "43", "embeddedhints-e1" },
        { "/api/hint/e2", "42", "embeddedhints-e2" },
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

TF_ROWS(probes_embeddedhints);
