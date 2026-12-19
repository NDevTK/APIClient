#include "test_forced_rows.h"

/* The rows of the `textcontents` document (fixture/textcontents.h): each block's height; Chrome for Testing
   155.0.8059.84 gives every value they expect. */
static void probes_textcontents(const char *js, Probe *tab, int *n) {
    static const struct { const char *key, *want, *why; } ROWS[] = {
        { "a", "50", "a `contents` parent's `line-height` does not reach its text's wrapper" },
        { "b", "50", "a `contents` parent's `vertical-align` moved its text's wrapper" },
        { "c", "40", "a `contents` parent's `white-space: pre` does not keep its text's newline" },
        { "e", "50", "one `contents` parent's texts around an inline box do not share its line height" },
        { "f", "20", "a smaller wrapper strut lowered the line below the root inline box's" },
        { "g", "30", "a shadow root's own text is not styled by its host" },
        { "h", "50", "a slot's `line-height` does not reach the text assigned to it" },
        { "i", "40", "a slot's `white-space: pre` does not keep its assigned text's newline" },
        { "j", "40", "the innermost of two `contents` parents does not style the text" },
    };
    const char *tc_why = NULL; int tc_tt = !!strstr(js, "\"/api/textcontents\"");
    unsigned i;

    fold_row(&tc_tt, &tc_why, tc_tt,
             "NOT REACHED: there is no /api/textcontents record at all, so the document aborted before its fetch");
    for (i = 0; i < COUNTOF(ROWS); i++)
        fold_row(&tc_tt, &tc_why, param_value_is(js, "/api/textcontents", ROWS[i].key, ROWS[i].want), ROWS[i].why);
    const Probe rows[] = {
        { "text-contents-wrapper", tc_tt, "/api/textcontents", SESS_EXPLORE, tc_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_textcontents);
