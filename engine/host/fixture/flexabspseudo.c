#include "test_forced_rows.h"

/* The rows of the `flexabspseudo` document (fixture/flexabspseudo.h): each box's border box in the viewport,
   X_Y_W_H; Chrome for Testing 155.0.8059.84 gives every value they expect. */
static void probes_flexabspseudo(const char *js, Probe *tab, int *n) {
    static const struct { const char *key, *want, *why; } ROWS[] = {
        { "c", "0_0_300_100", "Chrome: the column flex container is missized" },
        { "a", "0_0_300_80",
          "Chrome: css-flexbox-1 §9.7: a flexible item does not take the column container's free space" },
        { "s", "20_5_30_70",
          "Chrome: CSS 2.1 §10.6.4: an absolute box's top and bottom do not resolve against a column item's height" },
        { "d", "0_80_300_20", "Chrome: the column item after the flexible one is misplaced" },
        { "w", "0_100_300_70", "Chrome: a wrapping row container is not as tall as its two lines" },
        { "b", "0_100_200_30",
          "Chrome: css-flexbox-1 §9.4 step 11: an item is not stretched to its line in a wrapping container" },
        { "t", "20_100_30_30",
          "Chrome: CSS 2.1 §10.6.4: an absolute box's top and bottom do not resolve against a stretched item's height" },
        { "g", "0_100_10_10", "Chrome: the stretched item's own content is misplaced" },
        { "f", "200_100_50_30", "Chrome: the second item on the first line is misplaced" },
        { "e", "0_130_200_40", "Chrome: the item wrapped to the second line is misplaced" },
        { "z", "0_170_1280_4", "Chrome: the block after the wrapping container is misplaced" },
    };
    const char *at_why = NULL; int at_tt = !!strstr(js, "\"/api/flexabspseudo\"");
    unsigned i;

    fold_row(&at_tt, &at_why, at_tt,
             "NOT REACHED: there is no /api/flexabspseudo record at all, so the document aborted before its fetch");
    for (i = 0; i < COUNTOF(ROWS); i++)
        fold_row(&at_tt, &at_why, param_value_is(js, "/api/flexabspseudo", ROWS[i].key, ROWS[i].want),
                 ROWS[i].why);
    const Probe rows[] = {
        { "flex-item-abspos-height", at_tt, "/api/flexabspseudo", SESS_EXPLORE, at_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_flexabspseudo);
