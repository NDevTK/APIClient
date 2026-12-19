#include "test_forced_rows.h"

/* The rows of the `replacedpct` document (fixture/replacedpct.h): each shrink-to-fit box's border box width and
   its img's; Chrome for Testing 155.0.8059.84 gives every value they expect. */
static void probes_replacedpct(const char *js, Probe *tab, int *n) {
    static const struct { const char *key, *want, *why; } ROWS[] = {
        { "a", "200_200", "a percentage max-width is not its initial value for the max-content contribution" },
        { "b", "200_130", "a calculated max-width is not its initial value for the max-content contribution" },
        { "c", "0_0", "a percentage max-width does not compress the min-content contribution to zero" },
        { "d", "0_30", "a calculated max-width does not compress the min-content contribution to zero" },
        { "e", "150_165", "a calculated min-width is not resolved against zero for the max-content contribution" },
        { "f", "150_165", "a calculated min-width is not resolved against zero for the min-content contribution" },
        { "g", "0_30", "a calculated width does not compress the min-content contribution to zero" },
        { "h", "9_43.5", "the compressed min-content contribution does not keep the padding and borders" },
        { "i", "20_20", "the compressed min-content contribution is not floored by min-width" },
        { "j", "5_32.5", "a border-box img's compressed contribution does not keep its padding" },
        { "k", "0_30", "a max-width calculation with a zero percentage does not compress" },
    };
    const char *rp_why = NULL; int rp_tt = !!strstr(js, "\"/api/replacedpct\"");
    unsigned i;

    fold_row(&rp_tt, &rp_why, rp_tt,
             "NOT REACHED: there is no /api/replacedpct record, so the document aborted before its fetch; BUILD "
             "css-sizing-3 §5.2.1's contributions of a replaced box's cyclic inline sizes");
    for (i = 0; i < COUNTOF(ROWS); i++)
        fold_row(&rp_tt, &rp_why, param_value_is(js, "/api/replacedpct", ROWS[i].key, ROWS[i].want), ROWS[i].why);
    const Probe rows[] = {
        { "replaced-cyclic-percentage", rp_tt, "/api/replacedpct", SESS_EXPLORE, rp_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_replacedpct);
