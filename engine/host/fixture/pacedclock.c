#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "test_forced_rows.h"
#include "test_forced_host.h"
#include "solver/engine.h"
#include "fixture/pacedclock.h"

/* The moment the host last said real time reached, how many moments it said, and the first request a timer due later
   than that made (its `at`, 0 while none did). */
static double g_pc_reached;
static int g_pc_said, g_pc_early;

static void pacedclock_begin(void) {
    if (tf_exploring()) engine_pace_clock();
}

/* The driver calls a listener with no timer, so a driven path's request says nothing of when a timer fired. */
static void pacedclock_asked(const TfAsk *a) {
    const char *at = strstr(a->abs, "/api/pc-") ? strstr(a->abs, "?at=") : NULL;

    if (at && !strcmp(a->driven, PENDING_DRIVEN_NO) && atoi(at + 4) > g_pc_reached && !g_pc_early) g_pc_early = atoi(at + 4);
}

/* Real time reaches the moment the resting frontier waits for. */
static int pacedclock_pay(JSContext *ctx) {
    double ms = tf_exploring() ? engine_paced_wait() : 0.0;

    (void)ctx;
    if (ms == 0.0) return 0;
    engine_paced_reached(ms);
    g_pc_reached = ms;
    g_pc_said++;
    return 1;
}

/* The rows of the `pacedclock` document (fixture/pacedclock.h). */
static void probes_pacedclock(const char *js, Probe *tab, int *n) {
    static char early[160];
    const char *why[4] = { NULL }; int tt[4] = { 1, 1, 1, 1 };

    fold_row(&tt[0], &why[0], g_pc_said > 0, "the paced frontier never rested for a moment");
    snprintf(early, sizeof early, "the timer due at %d ms made its request before the host said that moment was reached",
             g_pc_early);
    fold_row(&tt[0], &why[0], g_pc_early == 0, early);
    fold_row(&tt[1], &why[1], param_value_is(js, "/api/pc-order", "seen", "1000.3000."),
             "the timers did not run in the order of their deadlines");
    fold_row(&tt[2], &why[2], param_value_is(js, "/api/pc-tick", "at", "1200"), "the interval's third firing never ran");
    fold_row(&tt[3], &why[3], param_value_is(js, "/api/pc-fork", "at", "7000") &&
                                  param_value_is(js, "/api/pc-fork", "at", "9000"),
             "a world of the fork never reached its own timer");
    const Probe rows[] = {
        { "pc-not-early", tt[0], "/api/pc-at", SESS_EXPLORE, why[0] },
        { "pc-order", tt[1], "/api/pc-order", SESS_EXPLORE, why[1] },
        { "pc-interval", tt[2], "/api/pc-tick", SESS_EXPLORE, why[2] },
        { "pc-fork", tt[3], "/api/pc-fork", SESS_EXPLORE, why[3] },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_pacedclock);
TF_HOST(pacedclock, .docs = TF_HOST_DOCS("pacedclock"), .begin = pacedclock_begin, .asked = pacedclock_asked,
        .pay = pacedclock_pay);
