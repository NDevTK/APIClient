#include "test_forced_rows.h"
#include "test_forced_host.h"
#include "solver/engine.h"
#include "fixture/focusring.h"

/* Whether the person's click was relayed to the exploring session of the `focusring` document. */
static int g_fr_relayed;

/* The document's host acts, at each consultation of its exploring session: the person's world states its click at once
   and ends, so no timeline waits on the person after it. */
static void focusring_consult(JSContext *ctx) {
    static const char *const acts[] = { TF_FOCUSRING_CLICK };

    (void)ctx;
    if (!tf_exploring() || g_fr_relayed) return;
    for (size_t i = 0; i < COUNTOF(acts); i++) {
        const char *why = engine_person_act_relayed(acts[i]);

        DCHECKF(why == NULL, "the fixture's relayed act %zu was refused: %s", i, why ? why : "");
    }
    engine_person_world_ended();
    g_fr_relayed = 1;
}

/* Its exploring session re-executes a person's presented world. */
static void focusring_begin(void) {
    if (tf_exploring()) engine_replays_person();
}

/* The rows of the `focusring` document (fixture/focusring.h). */
static void probes_focusring(const char *js, Probe *tab, int *n) {
    const char *ld_why = NULL, *ck_why = NULL;
    int ld_tt = 1, ck_tt = 1;

    fold_row(&ld_tt, &ld_why, param_unforced_is(js, "/api/fr-load", "v", "fv--"),
             "a script's focus before any press is not indicated");
    fold_row(&ck_tt, &ck_why, g_fr_relayed, "the person's click was never relayed to the exploring session");
    fold_row(&ck_tt, &ck_why, param_value_is(js, "/api/fr-click", "v", "f-_fv_f-_fv"),
             "the focus moves of and after the person's click are not indicated as in Chrome");
    const Probe rows[] = {
        { "focus-ring-script", ld_tt, "/api/fr-load", SESS_EXPLORE, ld_why },
        { "focus-ring-click", ck_tt, "/api/fr-click", SESS_EXPLORE, ck_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_focusring);
TF_HOST(focusring, .docs = TF_HOST_DOCS("focusring"), .begin = focusring_begin, .consult = focusring_consult);
