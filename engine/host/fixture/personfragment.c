#include "test_forced_rows.h"
#include "test_forced_host.h"
#include "solver/engine.h"
#include "fixture/personfragment.h"

/* Whether the person's address was relayed to the exploring session of the `personfragment` document. */
static int g_pf_relayed;

/* The document's host acts, at each consultation of its exploring session. */
static void personfragment_consult(JSContext *ctx) {
    if (!tf_exploring()) return;
    if (!g_pf_relayed) {
        const char *why = engine_person_act_relayed(TF_PERSONFRAGMENT_ACT);

        DCHECKF(why == NULL, "the fixture's relayed fragment navigation was refused: %s", why ? why : "");
        engine_person_world_ended();
        g_pf_relayed = 1;
    }
}

/* Its exploring session re-executes a person's presented world. */
static void person_world_begin(void) {
    if (tf_exploring()) engine_replays_person();
}

/* The rows of the `personfragment` document (fixture/personfragment.h): the relayed address was navigated to in the
   document, from the entry the page's timer made. */
static void probes_personfragment(const char *js, Probe *tab, int *n) {
    EmittedRec rec[4];
    int nrec = emitted_records(js, "/api/pf-hash", rec, (int)COUNTOF(rec)), page = 0;

    for (int i = 0; i < nrec; i++) page |= !emitted_rec_driven(&rec[i]);
    const char *why = NULL; int tt = 1;
    fold_row(&tt, &why, g_pf_relayed, "the person's address was never relayed to the exploring session");
    fold_row(&tt, &why, nrec > 0, "NOT REACHED: there is no /api/pf-hash record, so no hashchange reached the listener");
    fold_row(&tt, &why, page,
             "every /api/pf-hash record reads driven, so the relayed address was never navigated to by the forking session");
    fold_row(&tt, &why, param_value_is(js, "/api/pf-hash", "to", "person"),
             "no /api/pf-hash record carries the fragment the person entered");
    fold_row(&tt, &why, param_value_is(js, "/api/pf-hash", "from", "/pf-moved"),
             "the address was navigated to from another entry than the one the page's timer made");
    const Probe rows[] = {
        { "pf-person-fragment", tt, "/api/pf-hash", SESS_EXPLORE, why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_personfragment);
TF_HOST(personfragment, .docs = TF_HOST_DOCS("personfragment"), .begin = person_world_begin, .consult = personfragment_consult);
