#include "test_forced_rows.h"

/* The rows of the `tablehints` document (fixture/tablehints.h): every case agrees but the control. */
static void probes_tablehints(const char *js, Probe *tab, int *n) {
    static const struct { const char *path, *ok, *row; } WANT[] = {
        { "/api/hint/t1", "38", "tablehints-t1" },
        { "/api/hint/t2", "38", "tablehints-t2" },
        { "/api/hint/t3", "38", "tablehints-t3" },
        { "/api/hint/t4", "38", "tablehints-t4" },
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

TF_ROWS(probes_tablehints);
