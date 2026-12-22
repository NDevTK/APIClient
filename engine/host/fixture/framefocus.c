#include "test_forced_rows.h"
#include "test_forced_host.h"
#include "solver/engine.h"
#include "fixture/framefocus.h"

/* Whether the person's clicks were relayed to the exploring session of the `framefocus` document. */
static int g_ff_relayed;

/* The document's host acts, at each consultation of its exploring session: the person's world states its three
   clicks and ends. */
static void framefocus_consult(JSContext *ctx) {
    static const char *const acts[] = { TF_FRAMEFOCUS_DIV, TF_FRAMEFOCUS_IN1, TF_FRAMEFOCUS_IN2 };

    (void)ctx;
    if (!tf_exploring() || g_ff_relayed) return;
    for (size_t i = 0; i < COUNTOF(acts); i++) {
        const char *why = engine_person_act_relayed(acts[i]);

        DCHECKF(why == NULL, "the fixture's relayed click %zu was refused: %s", i, why ? why : "");
    }
    engine_person_world_ended();
    g_ff_relayed = 1;
}

/* Its exploring session re-executes a person's presented world. */
static void person_world_begin(void) {
    if (tf_exploring()) engine_replays_person();
}

/* Whether some record of `url` reads undriven (the person's act led to it) with `p`=`v` and, when `p2` is given,
   `p2`=`v2`. */
static int ff_person_record(const char *js, const char *url, const char *p, const char *v, const char *p2,
                            const char *v2) {
    EmittedRec rec[8];
    int n = emitted_records(js, url, rec, (int)COUNTOF(rec)), page = 0;

    for (int i = 0; i < n; i++) page |= !emitted_rec_driven(&rec[i]);
    return page && param_value_is(js, url, p, v) && (!p2 || param_value_is(js, url, p2, v2));
}

/* The rows of the `framefocus` document (fixture/framefocus.h), measured against Chrome 155.0.8059.84 with a
   cross-origin (out-of-process) frame: the click on the div focused the frame, so its Window fired `focus` with
   hasFocus() true and the body active; the click on the first input focused it with hasFocus() true; the second
   input's focus blurs the first, its related target the second. */
static void probes_framefocus(const char *js, Probe *tab, int *n) {
    const char *wf_why = NULL, *f1_why = NULL, *b1_why = NULL;
    int wf_tt = 1, f1_tt = 1, b1_tt = 1;

    fold_row(&wf_tt, &wf_why, g_ff_relayed, "the person's clicks were never relayed to the exploring session");
    fold_row(&wf_tt, &wf_why, !!strstr(js, "\"/api/ff-winfocus"),
             "NOT REACHED: no /api/ff-winfocus record, so the click on the div focused nothing: a click whose "
             "target is no focusable area runs no focusing steps for its document's viewport");
    fold_row(&wf_tt, &wf_why, ff_person_record(js, "/api/ff-winfocus", "hf", "true", "ae", "BODY"),
             "no undriven /api/ff-winfocus record reads hf=true and ae=BODY: the frame's focus did not enter it");
    fold_row(&f1_tt, &f1_why, ff_person_record(js, "/api/ff-focus1", "hf", "true", "ae", "ffIn1"),
             "no undriven /api/ff-focus1 record reads hf=true and ae=ffIn1: the person's click did not focus the "
             "input of a document whose parent another instance holds");
    fold_row(&b1_tt, &b1_why, ff_person_record(js, "/api/ff-blur1", "rel", "ffIn2", NULL, NULL),
             "no undriven /api/ff-blur1 record reads rel=ffIn2: focusing the second input did not blur the first, "
             "so the old chain was not walked from the framed root the focus had entered");
    fold_row(&b1_tt, &b1_why, ff_person_record(js, "/api/ff-focus2", "hf", "true", "ae", "ffIn2"),
             "no undriven /api/ff-focus2 record reads hf=true and ae=ffIn2");
    const Probe rows[] = {
        { "ff-frame-focus", wf_tt, "/api/ff-winfocus", SESS_EXPLORE, wf_why },
        { "ff-input-focus", f1_tt, "/api/ff-focus1", SESS_EXPLORE, f1_why },
        { "ff-blur-within-frame", b1_tt, "/api/ff-blur1", SESS_EXPLORE, b1_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_framefocus);
TF_HOST(framefocus, .docs = TF_HOST_DOCS("framefocus"), .begin = person_world_begin, .consult = framefocus_consult);
