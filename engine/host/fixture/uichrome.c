#include "test_forced_rows.h"

/* The rows of the `uichrome` document (fixture/uichrome.h): each box's border box and offset in the viewport,
   WxH@X_Y; Chrome for Testing 155.0.8059.84 gives every value they expect. */
static void probes_uichrome(const char *js, Probe *tab, int *n) {
    static const struct { const char *key, *want, *why; } ROWS[] = {
        { "strip", "1280x34@0_0", "CSS 2.1 §10.3.3: the tab strip is not the viewport wide at its declared height" },
        { "tab", "260x28@8_6", "css-flexbox-1 §8.3: `flex-end` does not put the tab at the strip's bottom edge" },
        { "spinner", "10x10@18_15", "css-flexbox-1 §8.3: `center` does not centre the spinner in the tab" },
        { "bar", "1280x41@0_34", "CSS 2.1 §8.1: the toolbar's border box does not hold its bottom border" },
        { "back", "32x32@6_38", "css-flexbox-1 §9.6: the first button is not centred after the padding" },
        { "forward", "32x32@38_38", "css-flexbox-1 §9.5: the second button does not follow the first" },
        { "reload", "32x32@70_38", "css-flexbox-1 §9.5: the third button does not follow the second" },
        { "omnibox", "1166x30@108_39", "css-flexbox-1 §9.7: `flex-grow` does not give the omnibox the free space" },
    };
    const char *uc_why = NULL; int uc_tt = !!strstr(js, "\"/api/uichrome\"");
    unsigned i;

    fold_row(&uc_tt, &uc_why, uc_tt,
             "NOT REACHED: there is no /api/uichrome record at all, so the document aborted before its fetch");
    for (i = 0; i < COUNTOF(ROWS); i++)
        fold_row(&uc_tt, &uc_why, param_value_is(js, "/api/uichrome", ROWS[i].key, ROWS[i].want), ROWS[i].why);
    const Probe rows[] = {
        { "ui-chrome-layout", uc_tt, "/api/uichrome?", SESS_EXPLORE, uc_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_uichrome);
