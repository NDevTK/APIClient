#include "test_forced_rows.h"

/* The rows of the `windowthis` document (fixture/windowthis.h). */
static void probes_windowthis(const char *js, Probe *tab, int *n) {
    static const struct { const char *p, *why; } ONE[] = {
        { "dv", "HTML §7.2.2: document.defaultView is not the object `window` answers" },
        { "th", "ECMAScript §16.1.6: the top-level `this` is not the realm's [[GlobalThisValue]], `window`" },
        { "ie", "ECMAScript §19.2.1.1: an indirect eval's `this` is not the realm's [[GlobalThisValue]], `window`" },
        { "gt", "ECMAScript §19.1.1: `globalThis` is not `window`" },
        { "se", "HTML §7.2.2: `self` is not `window`" },
        { "fr", "HTML §7.2.2: `frames` is not `window`" },
        { "ww", "HTML §7.2.2: `window.window` is not `window`" },
        { "sl", "ECMAScript §10.2.1.2 step 5.a: a sloppy function's undefined `this` is not `window`" },
        { "pa", "HTML §7.2.2.4: a top-level navigable's `parent` is not `window`" },
        { "tp", "HTML §7.2.2.4: a top-level navigable's `top` is not `window`" },
        { "lt", "DOM §2.9 Dispatching events (inner invoke): a Window listener's callback `this` is not `window`" },
        { "lc", "DOM §2.2 Interface Event: a Window listener's `event.currentTarget` is not `window`" },
    };
    const char *wt_why = NULL; int wt_tt = 1;
    size_t i;
    fold_row(&wt_tt, &wt_why, !!strstr(js, "\"/api/winthis\""),
             "NOT REACHED: there is no /api/winthis record at all — the script threw before its fetch");
    for (i = 0; i < sizeof ONE / sizeof ONE[0]; i++)
        fold_value_only(&wt_tt, &wt_why, js, "/api/winthis", ONE[i].p, "1", ONE[i].why);
    fold_value_only(&wt_tt, &wt_why, js, "/api/winthis", "fn", "function",
                    "DOM §2.7: EventTarget's addEventListener is not reached through `window`");
    const Probe rows[] = {
        { "window-is-global-this", wt_tt, "/api/winthis", SESS_EXPLORE, wt_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_windowthis);
