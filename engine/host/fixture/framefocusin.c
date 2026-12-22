#include "test_forced_rows.h"
#include "test_forced_host.h"
#include "solver/engine.h"
#include "fixture/framefocusin.h"

/* Whether the person's click was relayed to the exploring session of the `framefocusin` document. */
static int g_ffi_relayed;

/* The document's host acts, at each consultation of its exploring session: the person's world states its click and
   ends. */
static void framefocusin_consult(JSContext *ctx) {
    static const char *const acts[] = { TF_FRAMEFOCUSIN_IN };

    (void)ctx;
    if (!tf_exploring() || g_ffi_relayed) return;
    for (size_t i = 0; i < COUNTOF(acts); i++) {
        const char *why = engine_person_act_relayed(acts[i]);

        DCHECKF(why == NULL, "the fixture's relayed act %zu was refused: %s", i, why ? why : "");
    }
    engine_person_world_ended();
    g_ffi_relayed = 1;
}

/* Its exploring session re-executes a person's presented world. */
static void framefocusin_begin(void) {
    if (tf_exploring()) engine_replays_person();
}

/* The row of the `framefocusin` document (fixture/framefocusin.h): HTML §6.6.4's focus update steps step 4 over a
   two-entry new chain designate the input before its `focus` event, so the listener reads it as the active
   element of a document that has focus. */
static void probes_framefocusin(const char *js, Probe *tab, int *n) {
    EmittedRec rec[8];
    int k = emitted_records(js, "/api/ffi-focus", rec, (int)COUNTOF(rec)), page = 0;
    const char *why = NULL;
    int tt = 1;

    for (int i = 0; i < k; i++) page |= !emitted_rec_driven(&rec[i]);
    fold_row(&tt, &why, g_ffi_relayed, "the person's click was never relayed to the exploring session");
    fold_row(&tt, &why, page,
             "NOT REACHED: no undriven /api/ffi-focus record, so the input's `focus` never fired: the focus update "
             "steps fired only `focusin` at the chain's second entry");
    fold_row(&tt, &why, page && param_value_is(js, "/api/ffi-focus", "ae", "ffiIn") &&
                            param_value_is(js, "/api/ffi-focus", "hf", "true"),
             "the input's `focus` listener read another active element, or a document without focus: step 4.1 did "
             "not designate the input");
    const Probe rows[] = {
        { "ffi-first-click-input", tt, "/api/ffi-focus", SESS_EXPLORE, why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_framefocusin);
TF_HOST(framefocusin, .docs = TF_HOST_DOCS("framefocusin"), .begin = framefocusin_begin,
        .consult = framefocusin_consult);
