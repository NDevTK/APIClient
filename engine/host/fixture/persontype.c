#include "test_forced_rows.h"
#include "test_forced_host.h"
#include "solver/engine.h"
#include "fixture/persontype.h"

/* Whether the person's keys were relayed to the exploring session of the `persontype` document. */
static int g_pt_relayed;

/* The document's host acts, at each consultation of its exploring session: the person's world states its acts at once
   and ends, so no timeline waits on the person after them. */
static void persontype_consult(JSContext *ctx) {
    (void)ctx;
    if (!tf_exploring() || g_pt_relayed) return;
    for (size_t i = 0; i < COUNTOF(TF_PERSONTYPE_ACTS); i++) {
        const char *why = engine_person_act_relayed(TF_PERSONTYPE_ACTS[i]);

        DCHECKF(why == NULL, "the fixture's relayed act was refused: %s", why ? why : "");
    }
    engine_person_world_ended();
    g_pt_relayed = 1;
}

/* Its exploring session re-executes a person's presented world. */
static void persontype_begin(void) {
    if (tf_exploring()) engine_replays_person();
}

/* The rows of the `persontype` document (fixture/persontype.h). */
static void probes_persontype(const char *js, Probe *tab, int *n) {
    const char *em_why = NULL, *st_why = NULL, *nu_why = NULL;
    int em_tt = 1, st_tt = 1, nu_tt = 1;

    fold_row(&em_tt, &em_why, g_pt_relayed, "the person's keys were never relayed to the exploring session");
    fold_row(&em_tt, &em_why, param_value_only_undriven(js, "/api/pt-email", "v", "a@c"),
             "typing a, b, Backspace, @ and c into an email field did not make its value a@c");
    fold_row(&em_tt, &em_why, param_value_is(js, "/api/pt-email", "s", "null"),
             "`selectionStart` of an email field is not null");
    fold_row(&st_tt, &st_why, param_value_only_undriven(js, "/api/pt-set", "v", "xy@hz"),
             "a character typed after a script set the value did not go to its end");
    fold_row(&nu_tt, &nu_why, param_value_only_undriven(js, "/api/pt-number", "v", 
                 "be.insertText.a..false_be.insertText....false_in.insertText....true_be.insertText.2..true_in.insertText.2..2.fal"
                 "se_be.insertText.e..2.false_in.insertText.e..true_be.deleteContentBackward...true_in.deleteContentBackward...2.false_be.insertText.0.3..2.false_in...0.3.false_ch...0.3.false"),
             "a number field's events, value or badInput are not Chrome's for the keys a, ., 2, e, Backspace and ArrowUp");
    const Probe rows[] = {
        { "person-types-email", em_tt, "/api/pt-email", SESS_EXPLORE, em_why },
        { "person-types-number", nu_tt, "/api/pt-number", SESS_EXPLORE, nu_why },
        { "person-types-after-set", st_tt, "/api/pt-set", SESS_EXPLORE, st_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_persontype);
TF_HOST(persontype, .docs = TF_HOST_DOCS("persontype"), .begin = persontype_begin, .consult = persontype_consult);
