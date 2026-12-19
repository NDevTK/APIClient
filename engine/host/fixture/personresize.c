#include "test_forced_rows.h"
#include "test_forced_host.h"
#include "solver/engine.h"
#include "solver/env_record.h"
#include "fixture/personresize.h"

/* Whether the person's resize was relayed to the exploring session of the `personresize` document. */
static int g_prz_relayed;

/* The document's host acts, at each consultation of its exploring session. */
static void personresize_consult(JSContext *ctx) {
    if (!tf_exploring()) return;
    /* The zone relays the reading the person's window stated before the resize act that shows it. */
    if (!g_prz_relayed) {
        uint32_t call = 0;
        const char *why;

        /* The display's first reading, which a host states before qjs_init (qjs_adopt_environment) and this
           instance draws where its page has not read it: a later reading is adopted only after it. */
        (void)env_record_answer(ENV_VIEWPORT_SIZE, 0);
        (void)env_record_answer(ENV_WINDOW_RECT, 0);
        why = env_record_adopt_display_reading(TF_PERSONRESIZE_READING, &call);

        DCHECKF(why == NULL && call == 1, "the fixture's display reading was refused: %s", why ? why : "");
        why = engine_person_act_relayed(TF_PERSONRESIZE_ACT);
        DCHECKF(why == NULL, "the fixture's relayed resize was refused: %s", why ? why : "");
        engine_person_world_ended();
        g_prz_relayed = 1;
    }
}

/* Its exploring session re-executes a person's presented world. */
static void person_world_begin(void) {
    if (tf_exploring()) engine_replays_person();
}

/* The rows of the `personresize` document (fixture/personresize.h): the relayed resize reached the forking session
   as the person's act, so the resize event it leads to fetches undriven with the second reading's width. */
static void probes_personresize(const char *js, Probe *tab, int *n) {
    EmittedRec rec[4];
    int nrec = emitted_records(js, "/api/prz-resized", rec, (int)COUNTOF(rec)), page = 0;

    for (int i = 0; i < nrec; i++) page |= !emitted_rec_driven(&rec[i]);
    const char *why = NULL; int tt = 1;
    fold_row(&tt, &why, g_prz_relayed, "the person's resize was never relayed to the exploring session");
    fold_row(&tt, &why, nrec > 0, "NOT REACHED: there is no /api/prz-resized record, so no resize event reached the "
                                  "listener");
    fold_row(&tt, &why, page,
             "every /api/prz-resized record reads driven, so only the tool's listener act called the listener: the "
             "relayed resize was never performed by the forking session");
    fold_row(&tt, &why, param_value_is(js, "/api/prz-resized", "w", "777"),
             "no /api/prz-resized record carries w=777, the width of the reading the relayed resize shows");
    fold_row(&tt, &why, param_value_is(js, "/api/prz-loaded", "m", "false") &&
                            param_value_is(js, "/api/prz-resized", "m", "true"),
             "`(max-width: 800px)` did not answer false at the first reading and true at the second: one identity "
             "named both, or the query read no display reading");
    const Probe rows[] = {
        { "prz-person-resize", tt, "/api/prz-resized", SESS_EXPLORE, why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_personresize);
TF_HOST(personresize, .docs = TF_HOST_DOCS("personresize"), .begin = person_world_begin, .consult = personresize_consult);
