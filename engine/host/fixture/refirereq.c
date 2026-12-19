#include "test_forced_rows.h"
#include "test_forced_host.h"
#include "core/frame/location_source.h"
#include "solver/solve.h"

/* The re-fire-of-a-request document's ask (fixture_ask_refirereq): solve_refire's answer, -1 before the ask. */
static int g_rr_a = -1;

/* The re-fire-of-a-request document's host act, asked at rest once its request search fired in `js`: one re-fire
   under a session marker. */
static void fixture_ask_refirereq(const char *js) {
    char hs[1024] = "";

    if (g_rr_a >= 0 || !s_rooted_source(js, "request", LOCATION_HASH_SRC, hs, sizeof hs) ||
        s_stage(js, "request", hs) != S_FIRED)
        return;
    g_rr_a = solve_refire(hs, "request", TF_REFIRE_A);
}

/* The document's host acts, at each consultation of its exploring session. */
static void refirereq_consult(JSContext *ctx) {
    if (!tf_exploring()) return;
    if (g_rr_a < 0) {
        char *rj = tf_result_text(ctx);

        CHECK(rj, "the fixture could not render the result document the re-fire act reads");
        fixture_ask_refirereq(rj);
        free(rj);
    }
}

/* The rows of the `refirereq` document (fixture/refirereq.h): the request class fires on the fragment's address,
   and a re-fire of its recipe under a session marker states that marker's record, though its payload carries no
   witness. The invented control is a marker no ask named, which no record may carry. */
static void probes_refirereq(const char *js, Probe *tab, int *n) {
    char hs[1024] = "";
    int hh = s_rooted_source(js, "request", LOCATION_HASH_SRC, hs, sizeof hs);
    const char *f_why = NULL, *r_why = NULL, *x_why = NULL;
    int f_tt = 1, r_tt = 1, x_tt = 1;

    fold_row(&f_tt, &f_why, hh && s_stage(js, "request", hs) == S_FIRED,
             "NOT REACHED: no fired request-class PoC is rooted in location.hash");
    fold_row(&r_tt, &r_why, g_rr_a == 1, "a re-fire of the request finding under a session marker was not queued");
    fold_row(&r_tt, &r_why, rf_record_has(js, TF_REFIRE_A, 0, "\"poc\":\"") == 1,
             "the re-fire of a request finding states no record under its session marker");
    fold_row(&r_tt, &r_why, !strstr(js, "\"diverged\":"), "the re-fire of a request finding diverged");
    fold_row(&x_tt, &x_why, rf_record_has(js, TF_REFIRE_A, 0, "\"poc\":\"") == 1,
             "NOT REACHED: the asked re-fire states no record, so the unasked marker's absence says nothing");
    fold_row(&x_tt, &x_why, rf_record_has(js, TF_REFIRE_B, 0, "\"poc\":") == -1,
             "a re-fire record carries a marker no ask named");
    const Probe rows[] = {
        { "rr-fired", f_tt, "rrOut", SESS_EXPLORE, f_why },
        { "rr-refired", r_tt, "rrOut", SESS_EXPLORE, r_why, .gate = "rr-fired" },
        { "rr-unasked", x_tt, "rrOut", SESS_EXPLORE, x_why, .gate = "rr-refired" },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_refirereq);
TF_HOST(refirereq, .docs = TF_HOST_DOCS("refirereq"), .consult = refirereq_consult);
