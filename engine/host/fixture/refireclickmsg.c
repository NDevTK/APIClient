#include "test_forced_rows.h"
#include "test_forced_host.h"
#include "solver/solve.h"

/* The re-fire-of-a-click-then-message document's ask (fixture_ask_refireclickmsg): solve_refire's answer, -1 before
   the ask. */
static int g_rc_a = -1;

/* The re-fire-of-a-click-then-message document's host act, asked at rest once its message search fired in `js`:
   one re-fire under a session marker. */
static void fixture_ask_refireclickmsg(const char *js) {
    char ms[1024] = "";

    if (g_rc_a >= 0 || s_stage_prefix(js, "innerHTML", "message.data", ms, sizeof ms) != S_FIRED) return;
    g_rc_a = solve_refire(ms, "innerHTML", TF_REFIRE_A);
}

/* The document's host acts, at each consultation of its exploring session. */
static void refireclickmsg_consult(JSContext *ctx) {
    if (!tf_exploring()) return;
    if (g_rc_a < 0) {
        char *rj = tf_result_text(ctx);

        CHECK(rj, "the fixture could not render the result document the re-fire act reads");
        fixture_ask_refireclickmsg(rj);
        free(rj);
    }
}

/* The rows of the `refireclickmsg` document (fixture/refireclickmsg.h): the message search fires on a path that
   clicked first, and a re-fire of its recipe under a session marker seats the click's drive, delivers the message
   after it and fires on the recipe's path. The invented control is a marker no ask named, which no record may
   carry. */
static void probes_refireclickmsg(const char *js, Probe *tab, int *n) {
    char ms[1024] = "";
    int st = s_stage_prefix(js, "innerHTML", "message.data", ms, sizeof ms);
    const char *f_why = NULL, *r_why = NULL, *x_why = NULL, *wa = "postMessage(" TF_REFIRE_A ",";
    int f_tt = 1, r_tt = 1, x_tt = 1;

    fold_row(&f_tt, &f_why, st == S_FIRED && s_field(js, "innerHTML", ms, "\"kind\":\"click\""),
             "NOT REACHED: no fired innerHTML PoC rooted in a message's data states the click act it needs");
    fold_row(&r_tt, &r_why, g_rc_a == 1, "a re-fire of the finding under a session marker was not queued");
    fold_row(&r_tt, &r_why, rf_record_has(js, TF_REFIRE_A, 0, wa) == 1,
             "the re-fire of a recipe with a click's drive and a message delivery states no poc carrying its own "
             "marker's witness");
    fold_row(&r_tt, &r_why, !strstr(js, "\"diverged\":"),
             "the re-fire of a recipe with a click's drive and a message delivery diverged");
    fold_row(&x_tt, &x_why, rf_record_has(js, TF_REFIRE_A, 0, "\"poc\":\"") == 1,
             "NOT REACHED: the asked re-fire states no record, so the unasked marker's absence says nothing");
    fold_row(&x_tt, &x_why, rf_record_has(js, TF_REFIRE_B, 0, "\"poc\":") == -1,
             "a re-fire record carries a marker no ask named");
    const Probe rows[] = {
        { "rc-fired", f_tt, "rcOut", SESS_EXPLORE, f_why },
        { "rc-refired", r_tt, "rcOut", SESS_EXPLORE, r_why, .gate = "rc-fired" },
        { "rc-unasked", x_tt, "rcOut", SESS_EXPLORE, x_why, .gate = "rc-refired" },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_refireclickmsg);
TF_HOST(refireclickmsg, .docs = TF_HOST_DOCS("refireclickmsg"), .consult = refireclickmsg_consult);
