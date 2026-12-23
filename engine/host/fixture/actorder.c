#include "test_forced_rows.h"
#include "test_forced_host.h"
#include "core/dom/document.h"
#include "solver/engine.h"
#include "fixture/actorder.h"

static bool g_ao_handed, g_ao_relayed;

/* The person presses, releases and moves twice while the reaction to the page's reply is busy: the host stands between steps
   here, and the frame and the messages come after it. */
static void actorder_act(JSContext *ctx) {
    static const EnginePointer ACTS[] = {
        { ENGINE_POINTER_PRESS, 50, 40, 50, 40, 0, 0, 0, 1, 0, 1, 1 },
        { ENGINE_POINTER_RELEASE, 50, 40, 50, 40, 0, 0, 0, 0, 0, 1, 2 },
        { ENGINE_POINTER_MOVE, 50, 41, 50, 41, 0, 1, 0, 0, 0, 0, 3 },
        { ENGINE_POINTER_MOVE, 50, 42, 50, 42, 0, 1, 0, 0, 0, 0, 4 }
    };

    if (g_ao_handed || !tf_seen_line("https://x.test/api/aow-held", PENDING_PINNED_NO, NULL)) return;
    for (size_t i = 0; i < COUNTOF(ACTS); i++) engine_person_pointer(document_doc(ctx), &ACTS[i]);
    g_ao_handed = true;
}

static void probes_actorder(const char *js, Probe *tab, int *n) {
    const char *why = NULL;
    int tt = 1;

    fold_row(&tt, &why, g_ao_handed, "NOT REACHED: the reaction to the page's reply never asked for /api/aow-held");
    fold_row(&tt, &why, param_unforced_is(js, "/api/aow", "v", TF_ACTORDER_LOG),
             "a waiting press did not go before a starved frame, a frame before the messages after it, or a move before the "
             "next starved frame");
    const Probe rows[] = { { "act-before-starved-frame", tt, "/api/aow", SESS_EXPLORE, why } };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

static void actorderrelay_begin(void) {
    if (tf_exploring()) engine_replays_person();
}

static void actorderrelay_consult(JSContext *ctx) {
    static const char *const ACTS[] = { TF_ACTORDER_ACTS };

    (void)ctx;
    if (!tf_exploring() || g_ao_relayed) return;
    for (size_t i = 0; i < COUNTOF(ACTS); i++) {
        const char *why = engine_person_act_relayed(ACTS[i]);

        DCHECKF(why == NULL, "the fixture's relayed act %zu was refused: %s", i, why ? why : "");
    }
    engine_person_world_ended();
    g_ao_relayed = true;
}

static void probes_actorderrelay(const char *js, Probe *tab, int *n) {
    const char *why = NULL;
    int tt = 1;

    fold_row(&tt, &why, g_ao_relayed, "NOT REACHED: the person's acts were never relayed");
    fold_row(&tt, &why, param_value_only_undriven(js, "/api/aor", "v", TF_ACTORDERRELAY_LOG),
             "a path re-executing the person's world did not take its due press before a starved frame, or a move before the "
             "next one");
    const Probe rows[] = { { "act-before-starved-frame-relayed", tt, "/api/aor", SESS_EXPLORE, why } };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_actorder);
TF_HOST(actorder, .docs = TF_HOST_DOCS("actorder"), .person_world = true, .act = actorder_act);
TF_ROWS(probes_actorderrelay);
TF_HOST(actorderrelay, .docs = TF_HOST_DOCS("actorderrelay"), .begin = actorderrelay_begin, .consult = actorderrelay_consult);
