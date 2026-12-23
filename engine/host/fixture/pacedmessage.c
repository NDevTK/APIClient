#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "test_forced_rows.h"
#include "test_forced_host.h"
#include "solver/engine.h"
#include "fixture/pacedmessage.h"

/* The moment the host last said real time reached; whether the peer posted; and the moments reached when the first
   request of each message's listener was made, -1 while none was. */
static double g_pm_reached, g_pm_near = -1, g_pm_far = -1;
static int g_pm_posted;

/* Named residual. Not covered: a paced path's residue under another build. It names no reply, so its replay asks again,
   and an answer comes at another moment of real time than the recording took it at, on the other side of this
   document's timers. Only a person's world is paced outside this program (main.c's qjs_pace_clock), and none is
   resumed. Next diff builds: a recipe that places each answer among its path's questions. Absence shows as:
   engine/replaygate.mjs asking no resume of this document under another build. */
static void pacedmessage_begin(void) {
    if (tf_resuming_other_build()) {
        printf("NOT ASKED: a paced document's residue is not resumed under another build\n");
        fflush(stdout);
        exit(1);
    }
    if (tf_exploring()) engine_pace_clock();
}

static void pacedmessage_asked(const TfAsk *a) {
    if (strcmp(a->driven, PENDING_DRIVEN_NO)) return;
    if (strstr(a->abs, "/api/pm-near") && g_pm_near < 0) g_pm_near = g_pm_reached;
    if (strstr(a->abs, "/api/pm-far") && g_pm_far < 0) g_pm_far = g_pm_reached;
}

static void pacedmessage_post(JSContext *ctx) {
    int64_t furthest = 0;
    Flow *f;

    g_pm_posted = 1;
    for (int i = 0; (f = flow_at(i)) != NULL; i++)
        if (engine_reply_clock(f) > furthest) furthest = engine_reply_clock(f);
    fixture_post_from_peer(ctx, "pmpeer", "near", "https://peer.example", NULL, NULL, furthest + TF_PACEDMESSAGE_NEAR_WORK);
    fixture_post_from_peer(ctx, "pmpeer", "far", "https://peer.example", NULL, NULL, furthest + TF_PACEDMESSAGE_FAR_WORK);
}

/* The peer posts once the frontier rests for the timer. Real time stands before the timer until the undriven world has
   taken the first message, whichever worlds the order serves meanwhile; after that it reaches each moment rested for. */
static int pacedmessage_pay(JSContext *ctx) {
    double ms = tf_exploring() ? engine_paced_wait() : 0.0;

    if (ms == 0.0) return 0;
    if (ms >= 30000 && !g_pm_posted) { pacedmessage_post(ctx); return 1; }
    if (ms >= 30000 && g_pm_near < 0) return 0;
    engine_paced_reached(ms);
    g_pm_reached = ms;
    return 1;
}

/* The rows of the `pacedmessage` document (fixture/pacedmessage.h). */
static void probes_pacedmessage(const char *js, Probe *tab, int *n) {
    const char *why[3] = { NULL }; int tt[3] = { 1, 1, 1 };

    fold_row(&tt[0], &why[0], g_pm_posted, "NOT REACHED: the frontier never rested for the timer, so no peer posted");
    fold_row(&tt[0], &why[0], g_pm_near >= 0 && g_pm_near < 30000,
             "the message due before the timer was not delivered while real time stood before the timer");
    fold_row(&tt[1], &why[1], param_value_is(js, "/api/pm-timer", "seen", "1"),
             "the timer did not run between the two messages");
    fold_row(&tt[1], &why[1], g_pm_far >= 30000, "the message due past the timer was delivered before its moment");
    fold_row(&tt[2], &why[2], param_value_is(js, "/api/pm-far", "arm", "long") &&
                                  param_value_is(js, "/api/pm-far", "arm", "short"),
             "a world of the first message's fork never took the second");
    const Probe rows[] = {
        { "pm-near", tt[0], "/api/pm-near", SESS_EXPLORE, why[0] },
        { "pm-far", tt[1], "/api/pm-far", SESS_EXPLORE, why[1] },
        { "pm-worlds", tt[2], "/api/pm-far", SESS_EXPLORE, why[2] },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_pacedmessage);
TF_HOST(pacedmessage, .docs = TF_HOST_DOCS("pacedmessage"), .begin = pacedmessage_begin, .asked = pacedmessage_asked,
        .pay = pacedmessage_pay);
