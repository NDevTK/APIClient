#include "test_forced_rows.h"

/* The rows of the `replacedcontent` document (fixture/replacedcontent.h), read from the specs. */
static void probes_replacedcontent(const char *js, Probe *tab, int *n) {
    static const struct { const char *key, *want, *why; } ROWS[] = {
        { "cr", "0", "CSSOM VIEW §6 getClientRects() step 1: a canvas's fallback span has client rectangles" },
        { "cw", "0", "CSSOM VIEW §6: a canvas's fallback span has a bounding rectangle with a width" },
        { "dw", "0", "CSSOM VIEW §7: a block in a canvas's fallback has an offsetWidth" },
        { "vw", "0", "CSSOM VIEW §6: a span inside a video has a bounding rectangle with a width" },
        { "or", "1", "HTML §15.4.1: a block in an object's rendered fallback has no client rectangle" },
        { "ow", "40", "HTML §15.4.1: a 40px block in an object's rendered fallback is not 40 wide" },
    };
    const char *rc_why = NULL; int rc_tt = !!strstr(js, "\"/api/replacedcontent\"");
    unsigned i;

    fold_row(&rc_tt, &rc_why, rc_tt,
             "NOT REACHED: there is no /api/replacedcontent record, so the document stopped before its fetch");
    for (i = 0; i < COUNTOF(ROWS); i++)
        fold_row(&rc_tt, &rc_why, param_value_is(js, "/api/replacedcontent", ROWS[i].key, ROWS[i].want),
                 ROWS[i].why);
    const Probe rows[] = {
        { "replaced-content-box", rc_tt, "/api/replacedcontent", SESS_EXPLORE, rc_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_replacedcontent);
