#include "test_forced_rows.h"

/* The rows of the `quirkhints` document (fixture/quirkhints.h): each list's values, a case after another. */
static void probes_quirkhints(const char *js, Probe *tab, int *n) {
    static const struct { const char *row, *path, *v; } WANT[] = {
        { "quirkhints-quirks", "/api/hint/quirks",
          "rgb(255%2C%200%2C%200)%7C16px%7C400%7Cnormal%7Cnormal%7Cnormal%7Cnormal%7Cstart~rgb(0%2C%20255%2C%200)~r"
          "gb(255%2C%200%2C%200)~rgb(18%2C%2052%2C%2086)~rgb(255%2C%200%2C%200)~rgb(1%2C%202%2C%203)~BackCompat" },
    };

    for (size_t i = 0; i < COUNTOF(WANT); i++) {
        const char *why = NULL;
        int tt = 1;

        fold_row(&tt, &why, param_value_only_undriven(js, WANT[i].path, "v", WANT[i].v),
                 "NOT REACHED, or a case's values are not Chrome's");
        const Probe rows[] = { { WANT[i].row, tt, WANT[i].path, SESS_EXPLORE, why } };
        probes_append(tab, n, rows, (int)COUNTOF(rows));
    }
}

TF_ROWS(probes_quirkhints);
