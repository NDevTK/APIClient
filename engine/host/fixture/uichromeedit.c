#include "test_forced_rows.h"

/* The rows of the `uichromeedit` document (fixture/uichromeedit.h): each box's border box and offset in the
   viewport, WxH@X_Y; Chrome for Testing 155.0.8059.84 gives every value they expect. */
static void probes_uichromeedit(const char *js, Probe *tab, int *n) {
    static const struct { const char *key, *want, *why; } ROWS[] = {
        { "tab", "260x28@8_6", "css-flexbox-1 §8.3: `flex-end` does not put the tab at the strip's bottom edge" },
        { "spinner", "5.65625x10@18_15",
          "css-flexbox-1 §9.7: the spinner's shrink share is not Blink's LineFlexer share rounded to 1/64 px" },
        { "title", "226.34375x10@31.65625_15",
          "css-flexbox-1 §9.7: the title's shrink share is not Blink's LineFlexer share rounded to 1/64 px" },
        { "bar", "1280x41@0_34", "CSS 2.1 §8.1: the toolbar's border box does not hold its bottom border" },
        { "omnibox", "1166x34@108_37", "css-flexbox-1 §9.7: the editing omnibox's border box is not its flexed size" },
        { "caret", "1x16@124_39", "CSS 2.1 §10.8.1: a top-aligned caret is not at its line box's top" },
    };
    const char *ue_why = NULL; int ue_tt = !!strstr(js, "\"/api/uichromeedit\"");
    unsigned i;

    fold_row(&ue_tt, &ue_why, ue_tt,
             "NOT REACHED: there is no /api/uichromeedit record at all, so the document aborted before its fetch");
    for (i = 0; i < COUNTOF(ROWS); i++)
        fold_row(&ue_tt, &ue_why, param_value_is(js, "/api/uichromeedit", ROWS[i].key, ROWS[i].want), ROWS[i].why);
    const Probe rows[] = {
        { "ui-chrome-edit-layout", ue_tt, "/api/uichromeedit", SESS_EXPLORE, ue_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_uichromeedit);
