#include "test_forced_rows.h"
#include "test_forced_host.h"
#include "solver/engine.h"
#include "fixture/reopen.h"

/* Whether the person's close was relayed to the exploring session of the `reopen` document. */
static int g_ro_closed;

static void reopen_begin(void) {
    if (tf_exploring()) engine_replays_person();
}

static void reopen_consult(JSContext *ctx) {
    if (!tf_exploring() || g_ro_closed || engine_sched_events() < TF_REOPEN_CLOSE_AT) return;
    {
        const char *why = engine_person_act_relayed(TF_REOPEN_ACT);

        DCHECKF(why == NULL, "the fixture's relayed close was refused: %s", why ? why : "");
    }
    engine_person_world_ended();
    g_ro_closed = 1;
}

/* The rows of the `reopen` document (fixture/reopen.h). */
static void probes_reopen(const char *js, Probe *tab, int *n) {
    EmittedRec rec[4];
    const char *why = NULL; int tt = 1;

    fold_row(&tt, &why, g_ro_closed, "the person's close was never relayed to the exploring session");
    fold_row(&tt, &why, emitted_records(js, "/api/ro-clicked", rec, (int)COUNTOF(rec)) > 0,
             "NOT REACHED: there is no /api/ro-clicked record, so no drive called the inline handler");
    const Probe rows[] = {
        { "ro-closed", tt, "/api/ro-clicked", SESS_EXPLORE, why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_reopen);
TF_HOST(reopen, .docs = TF_HOST_DOCS("reopen"), .begin = reopen_begin, .consult = reopen_consult);
