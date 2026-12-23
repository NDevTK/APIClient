#include <stdlib.h>
#include <string.h>

#include "test_forced_rows.h"
#include "test_forced_host.h"
#include "core/dom/document.h"
#include "solver/engine.h"
#include "fixture/person_keys.h"
#include "fixture/personslow.h"

static const char *const PS_ACTS[] = { TF_PERSONSLOW_ACTS("psw") };

/* The requests the host answers late, once the page performed `after` acts, by the line that named each. */
static struct { const char *abs; int after; char *line; } g_ps_out[] = {
    { "https://x.test/api/psw-slow", 4, NULL }, { "https://x.test/api/psw-last", 5, NULL }
};
/* The moment real time reached, the acts handed (and at the last payment), those stated as the relayed document performs them, and the first that was
   not, owned. */
static double g_ps_reached;
static int g_ps_handed, g_ps_handed_was, g_ps_stated;
static char *g_ps_other;
static bool g_ps_relayed;

static void personslow_begin(void) {
    engine_pace_clock();
}

static int personslow_hold(const TfAsk *a) {
    for (size_t i = 0; i < COUNTOF(g_ps_out); i++)
        if (!strcmp(a->abs, g_ps_out[i].abs)) {
            if (!g_ps_out[i].line) g_ps_out[i].line = strdup(a->line);
            CHECK(g_ps_out[i].line != NULL, "the fixture could not keep the line it leaves unanswered");
            return 1;
        }
    return 0;
}

static int personslow_holds(const char *line) {
    for (size_t i = 0; i < COUNTOF(g_ps_out); i++)
        if (g_ps_out[i].line && tf_line_same_request(line, g_ps_out[i].line)) return 1;
    return 0;
}

/* The person clicks once the two answers are long due, types once the click was performed, and presses Stop once the page
   read the answer the host then gave. */
static void personslow_act(JSContext *ctx) {
    if (g_ps_handed == 0 && g_ps_reached >= 300) {
        person_keys_mouse(document_doc(ctx), "MouseDown 50,40", 0);
        person_keys_mouse(document_doc(ctx), "MouseUp 50,40", 0);
        g_ps_handed = 2;
    } else if (g_ps_handed == 2 && g_ps_stated == 2) {
        person_keys_tap(document_doc(ctx), "h");
        g_ps_handed = 4;
    } else if (g_ps_handed == 4 && tf_seen_line("https://x.test/api/psw-slow-log", PENDING_PINNED_NO, NULL)) {
        engine_person_command("Stop");
        g_ps_handed = 5;
    }
}

static void personslow_notice(const char *nz, size_t len) {
    static const char HEAD[] = "person.act\t";
    const size_t head = sizeof HEAD - 1;

    if (len < head || strncmp(nz, HEAD, head)) return;
    if (g_ps_stated < (int)COUNTOF(PS_ACTS) && strlen(PS_ACTS[g_ps_stated]) == len - head &&
        !memcmp(nz + head, PS_ACTS[g_ps_stated], len - head)) {
        g_ps_stated++;
    } else if (!g_ps_other) {
        g_ps_other = strndup(nz, len);
    }
}

/* Real time reaches the moment the resting page waits for, and each late answer is given once its acts are performed. */
static int personslow_pay(JSContext *ctx) {
    double ms = engine_paced_wait();
    int filled = 0;

    for (int i = 0; i < (int)COUNTOF(g_ps_out); i++) {
        char *line = g_ps_out[i].line;

        if (!line || g_ps_stated < g_ps_out[i].after) continue;
        g_ps_out[i].line = NULL;
        filled += tf_cold_late_answer(ctx, line, g_ps_out[i].abs);
        free(line);
    }
    if (ms > 0.0) {
        engine_paced_reached(ms);
        g_ps_reached = ms;
        filled++;
    }
    filled += g_ps_handed != g_ps_handed_was;   /* the page has an act to take */
    g_ps_handed_was = g_ps_handed;
    return filled;
}

/* The rows of the `personslow` document (fixture/personslow.h). */
static void probes_personslow(const char *js, Probe *tab, int *n) {
    const char *st_why = NULL, *lg_why = NULL;
    int st_tt = 1, lg_tt = 1;

    fold_row(&st_tt, &st_why, g_ps_handed > 0, "NOT REACHED: real time never passed the moment the person acts at");
    fold_row(&st_tt, &st_why, g_ps_other == NULL, g_ps_other);
    fold_row(&st_tt, &st_why, g_ps_stated == (int)COUNTOF(PS_ACTS),
             "an act handed while a request was out was not performed, or not stated where it stands among the answers");
    fold_row(&lg_tt, &lg_why, param_unforced_is(js, "/api/psw-slow-log", "v", TF_PERSONSLOW_LOG),
             "the page did not take the click and the key before the slow answer");
    fold_row(&lg_tt, &lg_why, !strstr(js, "/api/psw-last-log"), "the page read an answer of a request Stop had ended");
    const Probe rows[] = {
        { "ps-acts-while-out", st_tt, "pswI", SESS_EXPLORE, st_why },
        { "ps-order", lg_tt, "/api/psw-slow", SESS_EXPLORE, lg_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

static const char *const PSR_ACTS[] = { TF_PERSONSLOW_ACTS("psr") };

static void personslowrelay_begin(void) {
    if (tf_exploring()) engine_replays_person();
}

static void personslowrelay_consult(JSContext *ctx) {
    (void)ctx;
    if (!tf_exploring() || g_ps_relayed) return;
    for (size_t i = 0; i < COUNTOF(PSR_ACTS); i++) {
        const char *why = engine_person_act_relayed(PSR_ACTS[i]);

        DCHECKF(why == NULL, "the fixture's relayed act %zu was refused: %s", i, why ? why : "");
    }
    engine_person_world_ended();
    g_ps_relayed = true;
}

/* The rows of the `personslowrelay` document (fixture/personslow.h). */
static void probes_personslowrelay(const char *js, Probe *tab, int *n) {
    EmittedRec last[4];
    const int nlast = emitted_records(js, "/api/psr-last-log", last, (int)COUNTOF(last));
    const char *why = NULL;
    int tt = 1, page_read = 0;

    fold_row(&tt, &why, g_ps_relayed, "NOT REACHED: the person's acts were never relayed");
    fold_row(&tt, &why, param_value_only_undriven(js, "/api/psr-slow-log", "v", TF_PERSONSLOW_LOG),
             "a path re-executing the person's world took an answer before an act that world took first");
    for (int i = 0; i < nlast; i++) page_read |= !emitted_rec_driven(&last[i]);
    fold_row(&tt, &why, !page_read,
             "a path re-executing the person's world read an answer of a request its Stop had ended");
    const Probe rows[] = { { "ps-relay-order", tt, "/api/psr-slow", SESS_EXPLORE, why } };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_personslow);
TF_HOST(personslow, .docs = TF_HOST_DOCS("personslow"), .person_world = true, .begin = personslow_begin,
        .act = personslow_act, .hold = personslow_hold, .holds = personslow_holds, .pay = personslow_pay,
        .notice = personslow_notice);
TF_ROWS(probes_personslowrelay);
TF_HOST(personslowrelay, .docs = TF_HOST_DOCS("personslowrelay"), .begin = personslowrelay_begin,
        .consult = personslowrelay_consult);
