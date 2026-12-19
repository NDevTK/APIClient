#include "test_forced_rows.h"

/* The rows of the `flexautomargin` document (fixture/flexautomargin.h): each item's resolved margins, top/bottom/
   left/right; Chrome for Testing 155.0.8059.84 gives every value they expect. */
static void probes_flexautomargin(const char *js, Probe *tab, int *n) {
    static const struct { const char *key, *want, *why; } ROWS[] = {
        { "a", "40px/0px/0px/0px",
          "css-flexbox-1 §9.6 step 13: a row item's `auto` top margin is not the line's free space" },
        { "b", "20px/20px/0px/0px",
          "css-flexbox-1 §9.6 step 13: two `auto` cross margins do not split the free space" },
        { "c", "4px/36px/0px/0px",
          "css-flexbox-1 §9.6 step 13: an `auto` bottom margin is not the free space past a top one" },
        { "d", "0px/0px/0px/0px", "Chrome: an overflowing item's `auto` cross margins are not zero" },
        { "k", "0px/3px/0px/0px", "Chrome: an overflowing item's declared opposite cross margin is not kept" },
        { "l", "2px/0px/0px/0px", "Chrome: an overflowing item's `auto` end cross margin is not zero" },
        { "e", "15px/0px/0px/0px", "css-flexbox-1 §9.5 step 12: a column item's `auto` top margin is not its share" },
        { "f", "0px/15px/0px/0px",
          "css-flexbox-1 §9.5 step 12: a column item's `auto` bottom margin is not its share" },
        { "m", "0px/0px/0px/0px", "Chrome: a column item wider than its line has a nonzero `auto` left margin" },
        { "n", "0px/0px/10px/10px",
          "css-flexbox-1 §9.6 step 13: a column item's `auto` side margins do not centre it" },
    };
    const char *fa_why = NULL; int fa_tt = !!strstr(js, "\"/api/flexautomargin\"");
    unsigned i;

    fold_row(&fa_tt, &fa_why, fa_tt,
             "NOT REACHED: there is no /api/flexautomargin record at all, so the document aborted before its fetch");
    for (i = 0; i < COUNTOF(ROWS); i++)
        fold_row(&fa_tt, &fa_why, param_value_is(js, "/api/flexautomargin", ROWS[i].key, ROWS[i].want), ROWS[i].why);
    const Probe rows[] = {
        { "flex-auto-margin", fa_tt, "/api/flexautomargin", SESS_EXPLORE, fa_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_flexautomargin);
