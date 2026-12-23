#include "test_forced_rows.h"
#include "test_forced_host.h"
#include "solver/engine.h"
#include "fixture/overscroll.h"

/* Whether the person's acts were relayed to the exploring session of the `overscroll` document. */
static int g_ov_relayed;

/* The document's host acts, at each consultation of its exploring session: the person's world states its acts at once
   and ends, so no timeline waits on the person after them. */
static void overscroll_consult(JSContext *ctx) {
    (void)ctx;
    if (!tf_exploring() || g_ov_relayed) return;
    for (size_t i = 0; i < COUNTOF(TF_OVERSCROLL_ACTS); i++) {
        const char *why = engine_person_act_relayed(TF_OVERSCROLL_ACTS[i]);

        DCHECKF(why == NULL, "the fixture's relayed act was refused: %s", why ? why : "");
    }
    engine_person_world_ended();
    g_ov_relayed = 1;
}

/* Its exploring session re-executes a person's presented world. */
static void overscroll_begin(void) {
    if (tf_exploring()) engine_replays_person();
}

/* The rows of the `overscroll` document (fixture/overscroll.h), one a statement of the page's. */
static void probes_overscroll(const char *js, Probe *tab, int *n) {
    static const char *const R[][2] = {
        { "g0", "true%7Coverscroll-behavior%3A%20contain%3B%7Ccontain%7Ccontain%7Ccontain%7Ccontain%7Ccontain" },
        { "g1", "true%7Coverscroll-behavior%3A%20none%20auto%3B%7Cnone%20auto%7Cnone%7Cauto%7Cnone%7Cauto" },
        { "g2", "true%7Coverscroll-behavior%3A%20auto%20contain%3B%7Cauto%20contain%7Cauto%7Ccontain%7Cauto%7Ccon"
          "tain" },
        { "g3", "true%7Coverscroll-behavior%3A%20auto%3B%7Cauto%7Cauto%7Cauto%7Cauto%7Cauto" },
        { "g4", "true%7Coverscroll-behavior%3A%20chain%3B%7Cchain%7Cchain%7Cchain%7Cchain%7Cchain" },
        { "g5", "false%7C%7Cauto%7Cauto%7Cauto%7Cauto%7Cauto" },
        { "g6", "false%7C%7Cauto%7Cauto%7Cauto%7Cauto%7Cauto" },
        { "g7", "true%7Coverscroll-behavior%3A%20inherit%3B%7Cauto%7Cauto%7Cauto%7Cauto%7Cauto" },
        { "g8", "true%7Coverscroll-behavior%3A%20contain%20var(--x%2Cnone)%3B%7Ccontain%20none%7Ccontain%7Cnone%7"
          "Ccontain%7Cnone" },
        { "lg", "display%3A%20none%3B%20writing-mode%3A%20vertical-rl%3B%20overscroll-behavior-inline%3A%20contai"
          "n%3B%20overscroll-behavior-block%3A%20none%3B%7Cnone%20contain" },
        { "w1", "0%2C3" },
        { "w2", "5%2C3" },
        { "w3", "12%2C10" },
        { "w4", "12%2C10" },
        { "w5", "12%2C10" },
        { "w6", "12%2C10" },
        { "w7", "12%2C10" },
        { "w8", "17%2C10" },
        { "w9", "17%2C10" },
        { "w10", "17%2C13" },
        { "w11", "17%2C13" },
        { "w12", "17%2C13" },
        { "w13", "17%2C13" },
        { "w14", "17%2C13" },
        { "w15", "17%2C13" },
        { "w16", "17%2C16" },
        { "w17", "22%2C16" },
        { "w18", "29%2C23" },
        { "w19", "29%2C26" },
        { "w20", "34%2C26" },
        { "w21", "41%2C33" },
        { "w22", "41%2C33" },
        { "w23", "41%2C33" },
        { "w24", "41%2C33" },
        { "w25", "41%2C36" },
        { "w26", "46%2C36" },
        { "w27", "53%2C43" },
        { "w28", "53%2C46" },
        { "w29", "53%2C46" },
        { "w30", "53%2C46" },
        { "w31", "53%2C46%2C10" },
        { "w32", "53%2C46%2C20" },
        { "w33", "53%2C46%2C20" },
    };
    static char name[COUNTOF(R)][32], addr[COUNTOF(R)][32], msg[COUNTOF(R)][800], got[700];
    Probe rows[COUNTOF(R)];

    for (size_t i = 0; i < COUNTOF(R); i++) {
        const char *w = NULL;
        int t = 1;

        snprintf(name[i], sizeof name[i], "overscroll-%s", R[i][0]);
        snprintf(addr[i], sizeof addr[i], "/api/osb/%s", R[i][0]);
        if (!param_value_only_undriven(js, addr[i], "v", R[i][1])) {
            param_undriven_values(js, addr[i], "v", got, sizeof got);
            snprintf(msg[i], sizeof msg[i], "overscroll-behavior is read otherwise than Chrome reads it, or the wheel scrolled another box: `%s`", got);
            fold_row(&t, &w, 0, msg[i]);
        }
        rows[i] = (Probe){ name[i], t, "/api/osb/", SESS_EXPLORE, w };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_overscroll);
TF_HOST(overscroll, .docs = TF_HOST_DOCS("overscroll"), .begin = overscroll_begin, .consult = overscroll_consult);
