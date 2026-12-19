#include "test_forced_rows.h"

/* The rows of the `floattable` document (fixture/floattable.h): each table's border box and offset in the
   viewport, WxH@X_Y; Chrome for Testing 155.0.8059.84 gives every value they expect. */
static void probes_floattable(const char *js, Probe *tab, int *n) {
    static const struct { const char *key, *want, *why; } ROWS[] = {
        { "t1", "300x30@100_0", "css-tables-3 §3.9.1: an `auto` table does not shrink to the band beside a float" },
        { "t2", "350x10@0_150", "CSS 2.2 §9.5: a table wider than the band does not go below the float" },
        { "t3", "400x10@0_250", "CSS 2.2 §9.5: a `width: 100%` table does not resolve against the block" },
        { "t4", "200x10@200_300", "CSS 2.2 §9.5: an `auto` left margin does not push a table to the band's right" },
        { "a", "400x20@0_400", "css-tables-3 §3.9.1: an `auto` table is wider than its containing block" },
        { "m", "320x20@50_500", "css-tables-3 §3.9.1: an `auto` table's available width keeps its margins" },
        { "p", "400x30@0_600", "css-tables-3 §3.9.1: an `auto` table's padding and border widen it past the block" },
        { "f", "300x30@100_700", "CSS 2.2 §9.5: a table's margin beside a float narrows the band past the float" },
        { "g", "100x10@200_800", "CSS 2.2 §9.5: `auto` margins do not centre a table in the band" },
        { "w", "300x30@0_900", "CSS 2.2 §9.4.2: a 300px cell does not break five inline-blocks two to a line" },
        { "k", "300x30@0_1000", "CSS 2.2 §9.4.2: a 300px block does not break five inline-blocks two to a line" },
    };
    const char *ft_why = NULL; int ft_tt = !!strstr(js, "\"/api/floattable\"");
    unsigned i;

    fold_row(&ft_tt, &ft_why, ft_tt,
             "NOT REACHED: there is no /api/floattable record at all, so the document aborted before its fetch");
    for (i = 0; i < COUNTOF(ROWS); i++)
        fold_row(&ft_tt, &ft_why, param_value_is(js, "/api/floattable", ROWS[i].key, ROWS[i].want), ROWS[i].why);
    const Probe rows[] = {
        { "float-band-table", ft_tt, "/api/floattable", SESS_EXPLORE, ft_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_floattable);
