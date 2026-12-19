#include "test_forced_rows.h"

/* The rows of the `pseudostate` document (fixture/pseudostate.h). */
static void probes_pseudostate(const char *js, Probe *tab, int *n) {
    const char *ps_why = NULL; int ps_tt = 1;
    fold_row(&ps_tt, &ps_why, !!strstr(js, "\"/api/pseudostate\""),
             "NOT REACHED: there is no /api/pseudostate record, so a `matches()` threw or the document aborted");
    fold_row(&ps_tt, &ps_why,
             param_value_is(js, "/api/pseudostate", "r",
                            "false.none.true.block.false.false.true.true.true.false.false.none.2"),
             "HTML §4.16.3: `:popover-open`, `:modal` or `:open` answered other than Chrome 153 for this markup, or "
             "HTML §15.3.3's `[popover]:not(:popover-open)` rule did not decide the popover's `display`");
    const Probe rows[] = {
        { "element-state-pseudo-classes", ps_tt, "/api/pseudostate", SESS_EXPLORE, ps_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_pseudostate);
