#include "test_forced_rows.h"

/* The rows of the `actspress` document (fixture/actspress.h): a click on `apBtn` asked as the first act of its
   world reaches its listener (the armed control, without which the two absence rows below read a run stopped
   before that arm ran), and no click reaches it without the press's pointerdown or focus. */
static void probes_actspress(const char *js, Probe *tab, int *n) {
    static const char alone[] = "\"acts\":[{\"kind\":\"click\",\"target\":\"#apBtn\"";
    const char *ar_why = NULL, *pd_why = NULL, *fo_why = NULL;
    int ar_tt = 1, pd_tt = 1, fo_tt = 1;

    fold_row(&ar_tt, &ar_why, sq_witness_has(js, "/api/ap/click", alone, NULL),
             "NOT REACHED: no witness of an /api/ap/click record states a click on #apBtn as its world's first act");
    fold_row(&pd_tt, &pd_why, param_value_count_of(js, "/api/ap/click", "p", "false") == 0,
             "an /api/ap/click record with p=false: a click reached #apBtn's listener with no pointerdown fired at "
             "it first, which no person's click does (Pointer Events' handle native mouse down)");
    fold_row(&fo_tt, &fo_why, param_value_count_of(js, "/api/ap/click", "f", "false") == 0,
             "an /api/ap/click record with f=false: a click reached #apBtn's listener with the button unfocused, "
             "although the press runs the focusing steps on a click focusable target (Pointer Events' handle "
             "native mouse down)");
    const Probe rows[] = {
        { "acts-press-armed", ar_tt, "function apClick", SESS_EXPLORE, ar_why },
        { "acts-press-pointerdown", pd_tt, "function apDown", SESS_EXPLORE, pd_why },
        { "acts-press-focus", fo_tt, "function apFocus", SESS_EXPLORE, fo_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_actspress);
