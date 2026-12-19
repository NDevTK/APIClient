#include "test_forced_rows.h"

/* The rows of the `altbutton` document (fixture/altbutton.h). */
static void probes_altbutton(const char *js, Probe *tab, int *n) {
    /* HTML §15.4.2's fifth rule: a button whose natural dimensions are its alternative text on one line. */
    const char *ab_why = NULL; int ab_tt = 1;
    fold_row(&ab_tt, &ab_why, !!strstr(js, "\"/api/altbutton\""),
             "NOT REACHED: there is no /api/altbutton record, so the document aborted before its fetch");
    fold_row(&ab_tt, &ab_why, param_value_is(js, "/api/altbutton", "w1", "55"),
             "HTML §15.4.2 rule 5: the Image Button's natural width is not \"Go now\"'s 55.140625px advance");
    fold_row(&ab_tt, &ab_why, param_value_is(js, "/api/altbutton", "h1", "20"),
             "HTML §15.4.2 rule 5: the Image Button's natural height is not its one 20px line");
    fold_row(&ab_tt, &ab_why, param_value_is(js, "/api/altbutton", "w2", "63") &&
                              param_value_is(js, "/api/altbutton", "h2", "20"),
             "HTML §15.4.2 rule 5: the padded Image Button is not its label's line plus 8px of padding");
    const Probe rows[] = {
        { "alt-button-label", ab_tt, "/api/altbutton", SESS_EXPLORE, ab_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_altbutton);
