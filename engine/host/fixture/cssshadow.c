#include "test_forced_rows.h"
#include "fixture/cssshadow.h"

/* The rows of the `cssshadow` document (fixture/cssshadow.h). css-shadow-properties: `box-shadow`'s and
   `text-shadow`'s grammar, specified serialization, computed and resolved values matched Chrome 155's for every
   value the page tries. css-shadow-fork: after a fork, each world resolves the shadow its own style change set. */
static void probes_cssshadow(const char *js, Probe *tab, int *n) {
    const char *fk_why = NULL;
    int fk_tt = 1;

    fold_row(&fk_tt, &fk_why, param_value_is(js, "/api/cssshadowfork", "r", "R"),
             "no world where the storage read pinned `r` resolved its own red shadow after its style change");
    fold_row(&fk_tt, &fk_why, param_value_is(js, "/api/cssshadowfork", "r", "X"),
             "no world on the other arm resolved its inset shadow in the element's own colour");
    fold_row(&fk_tt, &fk_why, param_value_count(js, "/api/cssshadowfork", "r") == 2,
             "the fork did not end in exactly two worlds: a BAD world read another world's value or a stale one");
    const Probe rows[] = {
        { "css-shadow-properties", page_verdict(js, "/api/cssshadow", "CSSSHADOW"), "/api/cssshadow", SESS_EXPLORE },
        { "css-shadow-fork", fk_tt, "/api/cssshadowfork", SESS_EXPLORE, fk_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_cssshadow);
