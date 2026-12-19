#include "test_forced_rows.h"

/* The row of the `menulist` document (fixture/menulist.h): Chrome 155's drop-down box sizes and baselines. */
static void probes_menulist(const char *js, Probe *tab, int *n) {
    const char *why = NULL; int tt = 1;

    fold_row(&tt, &why, !!strstr(js, "\"/api/menulist\""),
             "NOT REACHED: no /api/menulist record, so the document aborted before its fetch (a select's layout)");
    fold_row(&tt, &why, param_value_is(js, "/api/menulist", "m",
                                       "125x19@14,22x19@14,35x19@14,24x17@13,61x31@24,59x19@14,112x19@14,41x19@14,"
                                       "44x19@14,24x32@20,83x19@14"),
             "a drop-down box is not Chrome 155's width x height at its baseline: MenuListIntrinsicInlineSize (the "
             "widest option label rounded up, plus 4, 1 and the 15px arrow unless `appearance: none`), "
             "MenuListIntrinsicBlockSize (the font's Height plus 2) and the inner element's baseline "
             "(core/layout/layout_text_control.c, intrinsic_size.c's menu list walk)");
    const Probe rows[] = {
        { "menu-list-size", tt, "/api/menulist", SESS_EXPLORE, why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_menulist);
