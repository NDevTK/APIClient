#include "test_forced_rows.h"
#include "test_forced_host.h"
#include "solver/engine.h"
#include "fixture/personwheel.h"

/* Whether the person's acts were relayed to the exploring session of the `personwheel` document. */
static int g_pw_relayed;

/* The document's host acts, at each consultation of its exploring session: the person's world states its acts at once
   and ends, so no timeline waits on the person after them. */
static void personwheel_consult(JSContext *ctx) {
    (void)ctx;
    if (!tf_exploring() || g_pw_relayed) return;
    for (size_t i = 0; i < COUNTOF(TF_PERSONWHEEL_ACTS); i++) {
        const char *why = engine_person_act_relayed(TF_PERSONWHEEL_ACTS[i]);

        DCHECKF(why == NULL, "the fixture's relayed act was refused: %s", why ? why : "");
    }
    engine_person_world_ended();
    g_pw_relayed = 1;
}

/* Its exploring session re-executes a person's presented world. */
static void person_world_begin(void) {
    if (tf_exploring()) engine_replays_person();
}

/* The rows of the `personwheel` document (fixture/personwheel.h). An undriven record is one the person's act made,
   where the tool's listener acts read driven. */
static void probes_personwheel(const char *js, Probe *tab, int *n) {
    static const struct { const char *name, *url, *param, *value, *why; } ROWS[] = {
        { "pw-event", "/api/pw-old", "d", "-37", "no undriven /api/pw-old record carries d=-37, the wheel's wheelDelta" },
        { "pw-passive", "/api/pw-old", "c", "false", "a wheel only passive listeners hear was cancelable" },
        { "pw-order", "/api/pw-old", "t", "0", "the box had scrolled before the wheel event was dispatched" },
        { "pw-cancelable", "/api/pw-no", "c", "true", "a wheel a blocking listener hears was not cancelable" },
        { "pw-box", "/api/pw-key", "b", "37", "the wheel over the box did not scroll it by its delta" },
        { "pw-page", "/api/pw-key", "y", "53", "the page is not where the uncanceled wheel over it leaves it" },
        { "pw-arrow", "/api/pw-up", "y", "93", "the down arrow did not scroll the page by 40 pixels" },
    };
    Probe rows[COUNTOF(ROWS) + 2];
    size_t i;

    for (i = 0; i < COUNTOF(ROWS); i++) {
        const char *why = NULL; int tt = 1;

        fold_row(&tt, &why, g_pw_relayed, "the person's acts were never relayed to the exploring session");
        fold_row(&tt, &why, param_value_only_undriven(js, ROWS[i].url, ROWS[i].param, ROWS[i].value), ROWS[i].why);
        rows[i] = (Probe){ ROWS[i].name, tt, ROWS[i].url, SESS_EXPLORE, why };
    }
    for (int k = 0; k < 2; k++) {
        const char *why = NULL; int tt = 1;

        fold_row(&tt, &why, param_value_is(js, "/api/pw-fork", "b", k ? "5" : "37"),
                 k ? "the world whose scroll listener moved the box does not read its own position"
                   : "the world that left the box alone does not read the wheel's position");
        rows[i + k] = (Probe){ k ? "pw-fork-moved" : "pw-fork-left", tt, "/api/pw-fork", SESS_EXPLORE, why };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_personwheel);
TF_HOST(personwheel, .docs = TF_HOST_DOCS("personwheel"), .begin = person_world_begin, .consult = personwheel_consult);
