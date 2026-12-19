#include "test_forced_rows.h"

/* The rows of the `staticposask` document (fixture/staticposask.h). */
static void probes_staticposask(const char *js, Probe *tab, int *n) {
    const char *sp_why = NULL; int sp_tt = 1;

    fold_row(&sp_tt, &sp_why, !!strstr(js, "\"/api/staticposask\""),
             "NOT REACHED: there is no /api/staticposask record at all, so the document aborted before its fetch");
    fold_row(&sp_tt, &sp_why, param_value_is(js, "/api/staticposask", "h", "100px"),
             "CSS 2.1 §10.6.4: the resolved `height` of an absolutely positioned box at its static position is not "
             "its 100px child's");
    fold_row(&sp_tt, &sp_why, param_value_is(js, "/api/staticposask", "t", "10px"),
             "CSSOM §9: a relatively positioned child's resolved `top: 10%` is not 10% of its absolutely "
             "positioned containing block's laid-out 100px");
    fold_row(&sp_tt, &sp_why, param_value_is(js, "/api/staticposask", "w", "40px"),
             "CSS 2.1 §10.3.7: the resolved shrink-to-fit `width` of an absolutely positioned box at its static "
             "position is not its 40px child's");
    fold_row(&sp_tt, &sp_why, param_value_is(js, "/api/staticposask", "y", "70"),
             "CSS 2.1 §10.6.4: the static top of a box appended to <html> after <body> is not 70px");
    fold_row(&sp_tt, &sp_why, param_value_is(js, "/api/staticposask", "x", "7"),
             "CSS 2.1 §10.3.7: the static left of a box appended to <html> is not <html>'s 7px content edge");
    const Probe rows[] = {
        { "static-position-under-a-resting-drive", sp_tt, "/api/staticposask", SESS_EXPLORE, sp_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_staticposask);
