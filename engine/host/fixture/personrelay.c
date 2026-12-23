#include "test_forced_rows.h"
#include "test_forced_host.h"
#include "solver/engine.h"
#include "fixture/personrelay.h"
#include "core/frame/location_source.h"

/* Whether the person's act was relayed to the exploring session of the `personrelay` document. */
static int g_pr_relayed;

/* The document's host acts, at each consultation of its exploring session. */
static void personrelay_consult(JSContext *ctx) {
    if (!tf_exploring()) return;
    /* The person's world states its click at once and ends: the exploring session performs the click where its due
       point holds, and no timeline waits on the person after it. */
    if (!g_pr_relayed) {
        static const char *const acts[] = { TF_PERSONRELAY_ACTS };

        for (size_t i = 0; i < COUNTOF(acts); i++) {
            const char *why = engine_person_act_relayed(acts[i]);

            DCHECKF(why == NULL, "the fixture's relayed act %zu was refused: %s", i, why ? why : "");
        }
        engine_person_world_ended();
        g_pr_relayed = 1;
    }
}

/* Its exploring session re-executes a person's presented world. */
static void person_world_begin(void) {
    if (tf_exploring()) engine_replays_person();
}

/* The rows of the `personrelay` document (fixture/personrelay.h): the relayed click reached the forking session as
   the person's act, so a record of its request reads undriven and carries the recorded point. */
static void probes_personrelay(const char *js, Probe *tab, int *n) {
    EmittedRec rec[4];
    int nrec = emitted_records(js, "/api/pr-clicked", rec, (int)COUNTOF(rec)), page = 0;

    for (int i = 0; i < nrec; i++) page |= !emitted_rec_driven(&rec[i]);
    const char *why = NULL; int tt = 1;
    fold_row(&tt, &why, g_pr_relayed, "the person's click was never relayed to the exploring session");
    fold_row(&tt, &why, nrec > 0, "NOT REACHED: there is no /api/pr-clicked record, so no click reached the button");
    fold_row(&tt, &why, page,
             "every /api/pr-clicked record reads driven, so only the tool's listener act clicked: the relayed "
             "person's click was never performed by the forking session");
    fold_row(&tt, &why, param_value_is(js, "/api/pr-clicked", "x", "7"),
             "no /api/pr-clicked record carries x=7, the relayed click's clientX");
    static const char step[] = "\"acts\":[{\"kind\":\"click\",\"target\":\"#prButton\",\"type\":\"click\",\"by\":\"person\"}]";
    char hs[1024] = "";
    int has = s_rooted_source(js, "innerHTML", LOCATION_HASH_SRC, hs, sizeof hs);
    const char *pwhy = NULL; int pt = 1;
    fold_row(&pt, &pwhy, has && s_stage(js, "innerHTML", hs) == S_FIRED,
             "the markup write behind the person's click did not fire a PoC");
    fold_row(&pt, &pwhy, s_field(js, "innerHTML", hs, step),
             "the proof does not state the person's click as its one act, so its steps do not perform it");
    const Probe rows[] = {
        { "pr-person-click", tt, "/api/pr-clicked", SESS_EXPLORE, why },
        { "pr-proof-act", pt, "'prOut'", SESS_EXPLORE, pwhy },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_personrelay);
TF_HOST(personrelay, .docs = TF_HOST_DOCS("personrelay"), .begin = person_world_begin, .consult = personrelay_consult);
