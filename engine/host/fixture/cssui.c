#include "test_forced_rows.h"
#include "fixture/cssui.h"

/* The rows of the `cssui` document (fixture/cssui.h). css-cursor-property: css-ui-4 §5.1.1's grammar, specified
   serialization and inherited computed value matched Chrome 155's for every value the page tries.
   css-cursor-fork: after a fork, each world resolves the `cursor` its own style change set. css-outline-property:
   css-ui-4 §3's outline longhands and shorthand matched Chrome 155's grammar, serializations and computed values.
   css-outline-fork: each of the same two worlds resolves the outline its own style change set.
   css-outline-initial: an omitted or `initial` outline component reads back and serializes as Chrome 155's. */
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
    const char *ol_why = NULL;
    int ol_tt = 1;

    fold_row(&ol_tt, &ol_why, param_value_is(js, "/api/cssoutlinefork", "r", "O"),
             "no world where the storage read pinned `w` resolved its own dashed outline after its style change");
    fold_row(&ol_tt, &ol_why, param_value_is(js, "/api/cssoutlinefork", "r", "A"),
             "no world on the other arm resolved its `auto` outline in its own colour");
    fold_row(&ol_tt, &ol_why, param_value_count(js, "/api/cssoutlinefork", "r") == 2,
             "the outline fork did not end in exactly two worlds: a BAD world read another world's outline");
    const char *us_why = NULL;
    int us_tt = 1;

    fold_row(&us_tt, &us_why, param_value_is(js, "/api/cssuserselectfork", "r", "N"),
             "no world where the storage read pinned `w` computed its own `user-select: none` on the element and "
             "its inheriting child");
    fold_row(&us_tt, &us_why, param_value_is(js, "/api/cssuserselectfork", "r", "A"),
             "no world on the other arm computed the `all` its `-webkit-user-select` alias set");
    fold_row(&us_tt, &us_why, param_value_count(js, "/api/cssuserselectfork", "r") == 2,
             "the user-select fork did not end in exactly two worlds: a BAD world read another world's value, or a "
             "world forked before the fork paragraph reached it");
    const Probe rows[] = {
        { "css-cursor-property", page_verdict(js, "/api/csscursor", "CSSCURSOR"), "/api/csscursor", SESS_EXPLORE },
        { "css-cursor-fork", fk_tt, "/api/cssuifork", SESS_EXPLORE, fk_why },
        { "css-outline-property", page_verdict(js, "/api/cssoutline", "CSSOUTLINE"), "/api/cssoutline", SESS_EXPLORE },
        { "css-outline-fork", ol_tt, "/api/cssoutlinefork", SESS_EXPLORE, ol_why },
        { "css-outline-initial", page_verdict(js, "/api/cssoutlineinitial", "CSSOUTLINEINITIAL"), "/api/cssoutlineinitial", SESS_EXPLORE },
        { "css-user-select-property", page_verdict(js, "/api/cssuserselect", "CSSUSERSELECT"), "/api/cssuserselect", SESS_EXPLORE },
        { "css-user-select-fork", us_tt, "/api/cssuserselectfork", SESS_EXPLORE, us_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_cssui);
