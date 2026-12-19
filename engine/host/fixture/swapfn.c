#include "test_forced_rows.h"

/* The rows of the `swapfn` document (fixture/swapfn.h): each helper's markup write exists only in a world where
   the handler that replaces it was driven before the handler that calls it. */
static void probes_swapfn(const char *js, Probe *tab, int *n) {
    char src[1024] = "", src2[1024] = "";
    int has = s_rooted_source(js, "innerHTML", "slice(1)", src, sizeof src);
    int has2 = s_rooted_source(js, "innerHTML", "substring(1)", src2, sizeof src2);
    const char *gu_why = NULL, *gs_why = NULL, *gk_why = NULL, *gp_why = NULL;
    int gu_tt = 1, gs_tt = 1, gk_tt = 1, gp_tt = 1;
    fold_row(&gu_tt, &gu_why, !!strstr(js, "\"/api/sw-text\""),
             "NOT REACHED: there is no /api/sw-text record, so swShowClick was never driven in a world without "
             "the replacement");
    fold_row(&gs_tt, &gs_why, !!strstr(js, "\"/api/sw-markup\""),
             "NOT REACHED: there is no /api/sw-markup record, so swShowClick was never driven in a world where "
             "swSwapClick had already replaced `render`");
    fold_row(&gk_tt, &gk_why, has,
             "NOT REACHED: no innerHTML @S record's source is the fragment's `slice(1)`, so the replaced "
             "`render`'s markup write was never reached tainted");
    fold_row(&gp_tt, &gp_why, has && s_stage(js, "innerHTML", src) == S_FIRED,
             "the replaced `render`'s markup write fired no PoC");
    fold_row(&gp_tt, &gp_why, has && s_field(js, "innerHTML", src, "\"deliveryPrefix\":\"#\""),
             "the replaced `render`'s PoC does not state its fragment delivery");
    fold_row(&gp_tt, &gp_why,
             has && s_names_in_order(js, "innerHTML", src, "\"handler\":\"swSwapClick\"",
                                     "\"handler\":\"swShowClick\""),
             "the replaced `render`'s PoC does not name the click on swSwapClick followed by the click on "
             "swShowClick, so it cannot be reproduced by delivering the fragment alone");
    const char *ou_why = NULL, *os_why = NULL, *ok_why = NULL, *op_why = NULL;
    int ou_tt = 1, os_tt = 1, ok_tt = 1, op_tt = 1;
    fold_row(&ou_tt, &ou_why, !!strstr(js, "\"/api/sw2-text\""),
             "NOT REACHED: there is no /api/sw2-text record, so sw2ShowClick was never driven in a world without "
             "the replacement");
    fold_row(&os_tt, &os_why, !!strstr(js, "\"/api/sw2-markup\""),
             "NOT REACHED: there is no /api/sw2-markup record, so sw2ShowClick was never driven in a world where "
             "sw2SwapClick had already replaced the closure's `ui.render`");
    fold_row(&ok_tt, &ok_why, has2,
             "NOT REACHED: no innerHTML @S record's source is the fragment's `substring(1)`, so the replaced "
             "`ui.render`'s markup write was never reached tainted");
    fold_row(&op_tt, &op_why, has2 && s_stage(js, "innerHTML", src2) == S_FIRED,
             "the replaced `ui.render`'s markup write fired no PoC");
    fold_row(&op_tt, &op_why, has2 && s_field(js, "innerHTML", src2, "\"deliveryPrefix\":\"#\""),
             "the replaced `ui.render`'s PoC does not state its fragment delivery");
    fold_row(&op_tt, &op_why,
             has2 && s_names_in_order(js, "innerHTML", src2, "\"handler\":\"sw2SwapClick\"",
                                      "\"handler\":\"sw2ShowClick\""),
             "the replaced `ui.render`'s PoC does not name the click on sw2SwapClick followed by the click on "
             "sw2ShowClick, so it cannot be reproduced by delivering the fragment alone");
    const Probe rows[] = {
        { "sw-global-unswapped", gu_tt, "swShowClick", SESS_EXPLORE, gu_why },
        { "sw-global-swapped", gs_tt, "swShowClick", SESS_EXPLORE, gs_why },
        { "sw-global-sink", gk_tt, "swShowClick", SESS_EXPLORE, gk_why },
        { "sw-global-poc", gp_tt, "swShowClick", SESS_EXPLORE, gp_why, .gate = "sw-global-sink" },
        { "sw-closure-unswapped", ou_tt, "sw2ShowClick", SESS_EXPLORE, ou_why },
        { "sw-closure-swapped", os_tt, "sw2ShowClick", SESS_EXPLORE, os_why },
        { "sw-closure-sink", ok_tt, "sw2ShowClick", SESS_EXPLORE, ok_why },
        { "sw-closure-poc", op_tt, "sw2ShowClick", SESS_EXPLORE, op_why, .gate = "sw-closure-sink" },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_swapfn);
