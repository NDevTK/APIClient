#include "test_forced_rows.h"
#include "test_forced_host.h"
#include "fixture/enterkey.h"

static size_t g_ek_handed;

static void enterkey_act(JSContext *ctx) {
    (void)ctx;
    person_keys_hand("ek", ENTERKEY_KEYS, COUNTOF(ENTERKEY_KEYS), &g_ek_handed);
}

/* The rows of the `enterkey` document (fixture/enterkey.h), one a case of the page's list: the events its keys made. */
static void probes_enterkey(const char *js, Probe *tab, int *n) {
    static const char *const R[] = {
        "keypress@a_beforeinput@a.insertText_input@a.insertText_keypress@a_beforeinput@a.insertLineBreak_"
        "change@a_click@ab.PointerEvent.true.0.-1_submit@FORM.ab",
        "keypress@b_beforeinput@b.insertLineBreak_submit@FORM.null",
        "keypress@c_beforeinput@c.insertLineBreak",
        "keypress@d_beforeinput@d.insertLineBreak",
        "keypress@e_click@eb.PointerEvent.true.0.-1_submit@FORM.eb",
        "keypress@e_click@e.PointerEvent.true.0.-1_input@e_change@e",
        "keypress@f_click@fb.PointerEvent.true.0.-1_submit@FORM.fb",
        "keypress@g_beforeinput@g.insertLineBreak_click@gb.PointerEvent.true.0.-1_invalid@g",
        "keypress@h_beforeinput@h.insertText_input@h.insertText_keypress@h_beforeinput@h.insertLineBreak_"
        "change@h_submit@FORM.null_search@h",
        "keypress@i_click@i.PointerEvent.true.0.-1",
        "keypress@i_click@i.PointerEvent.true.0.-1",
        "click@j.PointerEvent.true.0.-1",
        "keypress@k_click@k.PointerEvent.true.0.-1",
        "keypress@l_beforeinput@l.insertText_input@l.insertText_beforeinput@l.deleteContentBackward_"
        "input@l.deleteContentBackward_keypress@l_beforeinput@l.insertLineBreak",
        "keypress@m_beforeinput@m.insertText_input@m.insertText_change@m_blur@m",
        "keypress@n_beforeinput@n.insertText_input@n.insertText_keypress@n_beforeinput@n.insertLineBreak_"
        "input@n.insertLineBreak_change@n_blur@n",
        "keypress@o",
    };
    static char name[COUNTOF(R)][24], addr[COUNTOF(R)][24];
    Probe rows[COUNTOF(R)];

    for (size_t i = 0; i < COUNTOF(R); i++) {
        const char *w = NULL;
        int t = 1;

        snprintf(name[i], sizeof name[i], "ek-%zu", i);
        snprintf(addr[i], sizeof addr[i], "/api/ek/%zu", i);
        fold_row(&t, &w, g_ek_handed > 0, "NOT REACHED: the document never asked for the person's first key");
        fold_row(&t, &w, param_value_only_undriven(js, addr[i], "v", R[i]), "a case's events or values are not Chrome's");
        rows[i] = (Probe){ name[i], t, "/api/ek/", SESS_EXPLORE, w };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_enterkey);
TF_HOST(enterkey, .docs = TF_HOST_DOCS("enterkey"), .person_world = true, .act = enterkey_act);
