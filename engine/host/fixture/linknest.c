#include "test_forced_rows.h"

/* The rows of the `linknest` document (fixture/linknest.h): a linked sheet whose one `@layer` block is more
   than a work quantum to parse and to build reads back whole through CSSOM and the cascade. */
static void probes_linknest(const char *js, Probe *tab, int *n) {
    const char *ln_why = NULL; int ln_tt = 1;
    fold_row(&ln_tt, &ln_why, !!strstr(js, "\"/api/linknest\""),
             "NOT REACHED: no /api/linknest record, so the document whose linked sheet nests more than a work "
             "quantum in one `@layer` never read its sheet back");
    fold_row(&ln_tt, &ln_why, param_value_is(js, "/api/linknest", "n", "10002") &&
                              param_value_is(js, "/api/linknest", "f", "a%3Anot(.lnA)") &&
                              param_value_is(js, "/api/linknest", "w", "7px") &&
                              param_value_is(js, "/api/linknest", "h", "3px") &&
                              param_value_is(js, "/api/linknest", "d", "hsl(46deg, 10%, 96%)"),
             "the linked sheet's `@layer` does not read back as 10002 rules from a:not(.lnA), with its last rule's "
             "width:7px through the cascade, and its 1001-declaration rule's height and last custom property");
    const Probe rows[] = {
        { "link-sheet-nest", ln_tt, "/api/linknest", SESS_EXPLORE, ln_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_linknest);
