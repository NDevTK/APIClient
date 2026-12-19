#include "test_forced_rows.h"
#include "test_forced_host.h"
#include "solver/engine.h"
#include "fixture/persontraverse.h"

/* Whether the person's back button was relayed to the exploring session of the `persontraverse` document. */
static int g_pt_relayed;

/* The document's host acts, at each consultation of its exploring session. */
static void persontraverse_consult(JSContext *ctx) {
    if (!tf_exploring()) return;
    if (!g_pt_relayed) {
        const char *why = engine_person_act_relayed(TF_PERSONTRAVERSE_ACT);

        DCHECKF(why == NULL, "the fixture's relayed traversal was refused: %s", why ? why : "");
        engine_person_world_ended();
        g_pt_relayed = 1;
    }
}

/* Its exploring session re-executes a person's presented world. */
static void person_world_begin(void) {
    if (tf_exploring()) engine_replays_person();
}

/* The rows of the `persontraverse` document (fixture/persontraverse.h): the relayed traversal reached the forking
   session as the person's act, so the popstate it fires leads to a request that reads undriven and carries the
   first entry's state. */
static void probes_persontraverse(const char *js, Probe *tab, int *n) {
    EmittedRec rec[4];
    int nrec = emitted_records(js, "/api/pt-popped", rec, (int)COUNTOF(rec)), page = 0;

    for (int i = 0; i < nrec; i++) page |= !emitted_rec_driven(&rec[i]);
    const char *why = NULL; int tt = 1;
    fold_row(&tt, &why, g_pt_relayed, "the person's traversal was never relayed to the exploring session");
    fold_row(&tt, &why, nrec > 0,
             "NOT REACHED: there is no /api/pt-popped record, so no popstate reached the listener");
    fold_row(&tt, &why, page,
             "every /api/pt-popped record reads driven, so only the tool's listener act called the listener: the "
             "relayed traversal was never performed by the forking session");
    fold_row(&tt, &why, param_value_is(js, "/api/pt-popped", "at", "first"),
             "no /api/pt-popped record carries at=first, the state of the entry the traversal went back to");
    const Probe rows[] = {
        { "pt-person-traverse", tt, "/api/pt-popped", SESS_EXPLORE, why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_persontraverse);
TF_HOST(persontraverse, .docs = TF_HOST_DOCS("persontraverse"), .begin = person_world_begin, .consult = persontraverse_consult);
