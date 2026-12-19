#include "test_forced_rows.h"

/* The rows of the `gaevents` document (fixture/gaevents.h): CSS Animations Level 2 §5.1's start, iteration and
   end events reached the owning element's document in that order with the table's elapsed times. */
static void probes_gaevents(const char *js, Probe *tab, int *n) {
    const char *ge_why = NULL; int ge_tt = 1;
    fold_row(&ge_tt, &ge_why, !!strstr(js, "\"/api/gaevents\""),
             "NOT REACHED: no /api/gaevents record, so no animationend reached the document");
    fold_row(&ge_tt, &ge_why, param_value_is(js, "/api/gaevents", "seen", "start:0,iteration:0.05,end:0.1"),
             "the CSS animation events did not arrive as animationstart, animationiteration and animationend with "
             "elapsed times 0, 0.05 and 0.1");
    fold_row(&ge_tt, &ge_why, param_value_is(js, "/api/gaevents", "ok", "true"),
             "an event's target, animationName or animation was not the owning element, `geFade` and its "
             "CSSAnimation");
    fold_row(&ge_tt, &ge_why, param_value_is(js, "/api/gaevents", "c", "n2"),
             "AnimationEvent's constructor did not take animationName and elapsedTime from its dictionary");
    const Probe rows[] = {
        { "gaevents-dispatch", ge_tt, "/api/gaevents", SESS_EXPLORE, ge_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_gaevents);
