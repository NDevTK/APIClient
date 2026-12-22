#include "test_forced_rows.h"
#include "test_forced_host.h"
#include "fixture/persontype.h"

static size_t g_pt_handed;

static void persontype_act(JSContext *ctx) {
    (void)ctx;
    person_keys_hand("pt", PERSONTYPE_KEYS, COUNTOF(PERSONTYPE_KEYS), &g_pt_handed);
}

/* The rows of the `persontype` document (fixture/persontype.h). */
static void probes_persontype(const char *js, Probe *tab, int *n) {
    const char *em_why = NULL, *st_why = NULL, *nu_why = NULL;
    int em_tt = 1, st_tt = 1, nu_tt = 1;

    fold_row(&em_tt, &em_why, g_pt_handed > 0, "NOT REACHED: the document never asked for the person's first key");
    fold_row(&em_tt, &em_why, param_value_only_undriven(js, "/api/pt-email", "v", "a%40c"),
             "typing a, b, Backspace, @ and c into an email field did not make its value a@c");
    fold_row(&em_tt, &em_why, param_value_is(js, "/api/pt-email", "s", "null"),
             "`selectionStart` of an email field is not null");
    fold_row(&st_tt, &st_why, param_value_only_undriven(js, "/api/pt-set", "v", "xy%40hz"),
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
TF_HOST(persontype, .docs = TF_HOST_DOCS("persontype"), .person_world = true, .act = persontype_act);
