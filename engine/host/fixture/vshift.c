#include "test_forced_rows.h"

/* The rows of the `vshift` document (fixture/vshift.h): css-inline-3 §4.2.3's baseline-relative shifts. */
static void probes_vshift(const char *js, Probe *tab, int *n) {
    const char *vs_why = NULL; int vs_tt = 1;
    fold_row(&vs_tt, &vs_why, !!strstr(js, "\"/api/vshift\""),
             "NOT REACHED: no /api/vshift record, so the document aborted before its fetch");
    fold_row(&vs_tt, &vs_why, param_value_is(js, "/api/vshift", "s", "10") &&
                              param_value_is(js, "/api/vshift", "p", "-4"),
             "css-inline-3 §4.2.3: `-50%` of a 20px line-height does not lower the box 10px, or `4px` does not "
             "raise it 4px");
    fold_row(&vs_tt, &vs_why, param_value_is(js, "/api/vshift", "b", "6") &&
                              param_value_is(js, "/api/vshift", "u", "-10"),
             "css-inline-3 §4.2.3: `sub` does not drop the box a fifth of its parent's 30px, or `super` does not "
             "raise it a third");
    fold_row(&vs_tt, &vs_why, param_value_is(js, "/api/vshift", "n", "-5"),
             "css-inline-3 §4.2.3: an inline box's `5px` does not carry the atomic inline inside it");
    const Probe rows[] = {
        { "baseline-relative-shift", vs_tt, "/api/vshift", SESS_EXPLORE, vs_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_vshift);
