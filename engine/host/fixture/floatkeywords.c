#include "test_forced_rows.h"

/* The rows of the `floatkeywords` document (fixture/floatkeywords.h): computed and inline `float` and `clear` and
   the box's offset; Chrome for Testing 155.0.8059.84 gives every value they expect. */
static void probes_floatkeywords(const char *js, Probe *tab, int *n) {
    static const struct { const char *key, *want, *why; } ROWS[] = {
        { "a", "none_none_-_-_0_0", "`float: block-start` was not dropped" },
        { "b", "none_none_-_-_0_10", "`float: snap-block(10px)` was not dropped" },
        { "c", "none_none_-_-_0_20", "`float: top` was not dropped" },
        { "e", "none_none_-_-_0_30", "`clear: block-end` was not dropped" },
        { "f", "none_none_-_-_0_40", "`clear: both-inline` was not dropped" },
        { "g", "none_inline-start_-_inline-start_0_50", "`clear: inline-start` does not read back" },
        { "h", "none_inline-end_-_inline-end_0_60", "`clear: INLINE-END` does not read back lower-cased" },
    };
    const char *fk_why = NULL; int fk_tt = !!strstr(js, "\"/api/floatkeywords\"");
    unsigned i;

    fold_row(&fk_tt, &fk_why, fk_tt,
             "NOT REACHED: there is no /api/floatkeywords record at all, so the document aborted before its fetch");
    for (i = 0; i < COUNTOF(ROWS); i++)
        fold_row(&fk_tt, &fk_why, param_value_is(js, "/api/floatkeywords", ROWS[i].key, ROWS[i].want),
                 ROWS[i].why);
    const Probe rows[] = {
        { "float-chrome-keywords", fk_tt, "/api/floatkeywords", SESS_EXPLORE, fk_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_floatkeywords);
