#include "test_forced_rows.h"

/* The rows of the `translatepct` document (fixture/translatepct.h): css-transforms-1 §7's percentage
   translations against §5's reference box. */
static void probes_translatepct(const char *js, Probe *tab, int *n) {
    const char *tp_why = NULL; int tp_tt = 1;
    fold_row(&tp_tt, &tp_why, !!strstr(js, "\"/api/translatepct\""),
             "NOT REACHED: no /api/translatepct record, so the document aborted before its fetch");
    fold_row(&tp_tt, &tp_why, param_value_is(js, "/api/translatepct", "cx", "80") &&
                              param_value_is(js, "/api/translatepct", "cy", "90"),
             "css-transforms-1 §7: `translate(-50%, -50%)` on a 40x20 box at (100, 100) does not start at (80, 90)");
    fold_row(&tp_tt, &tp_why, param_value_is(js, "/api/translatepct", "b", "15") &&
                              param_value_is(js, "/api/translatepct", "k", "10"),
             "css-transforms-1 §5: `translateX(25%)` is not a quarter of the border box (15px), or of the content "
             "box (10px) under `transform-box: content-box`");
    fold_row(&tp_tt, &tp_why, param_value_is(js, "/api/translatepct", "pc", "320"),
             "css-transforms-1 §2: an ancestor's `translateY(50%)` of its 40px height does not carry its child 20px");
    const Probe rows[] = {
        { "translate-percentage", tp_tt, "/api/translatepct", SESS_EXPLORE, tp_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_translatepct);
