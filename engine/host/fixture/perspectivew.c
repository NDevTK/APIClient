#include "test_forced_rows.h"

/* The rows of the `perspectivew` document (fixture/perspectivew.h): css-transforms-2 §4.2's corners at w <= 0
   in a client rectangle, against Chrome 153.0.8010.12. */
static void probes_perspectivew(const char *js, Probe *tab, int *n) {
    const char *pw_why = NULL; int pw_tt = 1;
#define PW_IS(k, v) param_value_is(js, "/api/behindviewer", k, v)
    fold_row(&pw_tt, &pw_why, !!strstr(js, "\"/api/behindviewer\""),
             "NOT REACHED: no /api/behindviewer record, so the document aborted before its fetch");
    fold_row(&pw_tt, &pw_why, PW_IS("n", "0_0_100_100"),
             "css-transforms-2 §4.2: a box at w = -1 does not map its corners through the division by w");
    fold_row(&pw_tt, &pw_why, PW_IS("z", "0_0_100_100"),
             "css-transforms-2 §4.2: a box at w = 0 does not map its corners undivided");
    fold_row(&pw_tt, &pw_why, PW_IS("m", "-100_-100_200_400"),
             "css-transforms-2 §4.2: a box whose w changes sign across it does not enclose its four divided corners");
#undef PW_IS
    const Probe rows[] = {
        { "perspective-w", pw_tt, "/api/behindviewer", SESS_EXPLORE, pw_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_perspectivew);
