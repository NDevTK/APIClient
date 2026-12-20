#include "test_forced_rows.h"
#include "fixture/cssui.h"

/* The rows of the `cssui` document (fixture/cssui.h). css-cursor-property: css-ui-4 §5.1.1's grammar, specified
   serialization and inherited computed value matched Chrome 155's for every value the page tries.
   css-cursor-fork: after a fork, each world resolves the `cursor` its own style change set. */
static void probes_cssui(const char *js, Probe *tab, int *n) {
    const char *fk_why = NULL;
    int fk_tt = 1;

    fold_row(&fk_tt, &fk_why, param_value_is(js, "/api/cssuifork", "r", "W"),
             "no world where the storage read pinned `w` resolved `wait` on the element and its child after its "
             "own style change");
    fold_row(&fk_tt, &fk_why, param_value_is(js, "/api/cssuifork", "r", "G"),
             "no world on the other arm resolved its light-dark() url and `grab` on the element and its child");
    fold_row(&fk_tt, &fk_why, param_value_count(js, "/api/cssuifork", "r") == 2,
             "the fork did not end in exactly two worlds: a BAD world read another world's value or a stale one");
    const Probe rows[] = {
        { "css-cursor-property", strstr(js, "CSSCURSOROK") != NULL, "/api/csscursor", SESS_EXPLORE },
        { "css-cursor-fork", fk_tt, "/api/cssuifork", SESS_EXPLORE, fk_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_cssui);
