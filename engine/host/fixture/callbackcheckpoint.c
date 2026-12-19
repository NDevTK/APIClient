#include "test_forced_rows.h"

/* The rows of the `callbackcheckpoint` document (fixture/callbackcheckpoint.h): each second callback's log on the
   page's own run, every value Chrome 153.0.8010.12's. A driven record (an orphan drive of either callback) states
   what a callback computes and not the order the task ran them in, so it answers nothing here. */
static void probes_callbackcheckpoint(const char *js, Probe *tab, int *n) {
    /* `key` is the second callback's call, which the document spells literally. */
    static const struct { const char *row, *at, *quoted, *key, *why; } R[] = {
        { "cbckpt-raf", "/api/cbckpt-raf", "\"/api/cbckpt-raf\"", "ckptSecond('raf')",
          "HTML §8.12 \"run the animation frame callbacks\" invokes each callback with \"report\", and Web IDL "
          "§3.12's clean up performs a microtask checkpoint before the next callback (a.m.b, as Chrome logs)" },
        { "cbckpt-ro", "/api/cbckpt-ro", "\"/api/cbckpt-ro\"", "ckptSecond('ro')",
          "Resize Observer §3.4.5 step 2.4 invokes each observer's callback, and Web IDL §3.12's clean up performs "
          "a microtask checkpoint before the next observer's (a.m.b, as Chrome logs)" },
        { "cbckpt-io", "/api/cbckpt-io", "\"/api/cbckpt-io\"", "ckptSecond('io')",
          "Intersection Observer §3.2.5 step 3.5 invokes each observer's callback, and Web IDL §3.12's clean up "
          "performs a microtask checkpoint before the next observer's (a.m.b, as Chrome logs)" },
        { "cbckpt-po", "/api/cbckpt-po", "\"/api/cbckpt-po\"", "ckptSecond('po')",
          "Performance Timeline §5.3 step 3.3.9 invokes each observer's callback, and Web IDL §3.12's clean up "
          "performs a microtask checkpoint before the next observer's (a.m.b, as Chrome logs)" },
    };

    for (int i = 0; i < (int)COUNTOF(R); i++) {
        const char *why = NULL; int tt = 1;
        fold_row(&tt, &why, !!strstr(js, R[i].quoted), "NOT REACHED: the second callback made no request");
        fold_row(&tt, &why, param_value_only_undriven(js, R[i].at, "log", "a.m.b"), R[i].why);
        const Probe row[] = { { R[i].row, tt, R[i].key, SESS_EXPLORE, why } };
        probes_append(tab, n, row, 1);
    }
}

TF_ROWS(probes_callbackcheckpoint);
