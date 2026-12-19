#include "test_forced_rows.h"

/* The rows of the `framepair` document (fixture/framepair.h): a frame ahead of the clock beside two replies the
   host answers in one payment runs before, between and after their reactions. Which reply the host answers
   first is the host's order, so both are admitted. */
static void probes_framepair(const char *js, Probe *tab, int *n) {
    const char *why = NULL; int tt = 1;
    const int first = param_undriven_count(js, "/api/fprorder", "v", "frame-a-b") +
                      param_undriven_count(js, "/api/fprorder", "v", "frame-b-a");
    const int mid = param_undriven_count(js, "/api/fprorder", "v", "a-frame-b") +
                    param_undriven_count(js, "/api/fprorder", "v", "b-frame-a");
    const int last = param_undriven_count(js, "/api/fprorder", "v", "a-b-frame") +
                     param_undriven_count(js, "/api/fprorder", "v", "b-a-frame");

    fold_row(&tt, &why, first > 0 && last > 0,
             "NOT REACHED: /api/fprorder does not record the frame both before and after the two replies, so the "
             "frame was not raced against the first arrival at all");
    fold_row(&tt, &why, mid > 0,
             "the animation frame callback never ran between two replies answered in one payment: the delivery "
             "arm asks the deadline race before each arrival for a timer only, so a frame the first arrival "
             "preceded is not asked against the second");
    fold_row(&tt, &why, first + mid + last == param_undriven_count(js, "/api/fprorder", "v", NULL),
             "/api/fprorder recorded an order that is not the frame before, between or after the two replies");
    const Probe rows[] = {
        { "frame-race-pair", tt, "/api/fprorder", SESS_EXPLORE, why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_framepair);
