#include "test_forced_rows.h"

/* The rows of the `flexgap` document (fixture/flexgap.h): a box's border box and offset in the viewport,
   WxH@X_Y, or its width or left edge alone; Chrome for Testing 155.0.8059.84 gives every value they expect. */
static void probes_flexgap(const char *js, Probe *tab, int *n) {
    static const struct { const char *key, *want, *why; } ROWS[] = {
        { "a3", "50x10@120_0", "CSS Gaps §2.1: a `column-gap` does not separate fixed flex items" },
        { "b2", "50x10@125_100", "css-flexbox-1 §8.2: `space-between` does not divide what the gaps leave" },
        { "b3", "50x10@250_100", "css-flexbox-1 §8.2: `space-between` does not put the last item at the end" },
        { "g1", "93.328125x10@0_200", "css-flexbox-1 §9.7: the gaps are not taken from the free space items grow into" },
        { "g2", "93.34375x10@103.328125_200", "css-flexbox-1 §9.7: the middle item is not LineFlexer's rounded share" },
        { "g3", "93.328125x10@206.671875_200", "css-flexbox-1 §9.7: the last item is not LineFlexer's rounded share" },
        { "c4", "300x72@0_300", "css-flexbox-1 §9.4: a wrapping container's height does not add its `row-gap`" },
        { "w5", "100x20@0_352", "css-flexbox-1 §9.3: line breaking does not count the `column-gap`" },
        { "c5", "300x44@0_400", "css-flexbox-1 §9.2: a column's content height does not add its `row-gap`" },
        { "k3", "50x10@0_434", "css-flexbox-1 §9.5: a column's items are not separated by its `row-gap`" },
        { "c6", "174", "css-flexbox-1 §9.9.1: an `inline-flex` container's max-content width omits its gaps" },
        { "c7", "400x20@0_600", "CSS Gaps §2.3: a `row-gap` percentage of an indefinite height is not zero" },
        { "p2", "150x10@190_600", "CSS Gaps §2.3: a `column-gap` percentage does not resolve against the width" },
        { "p3", "150x10@0_610", "CSS Gaps §2.3: a `row-gap` percentage of an indefinite height is not zero" },
        { "c8", "100", "CSS Gaps §2.3: a percentage gap is not zero in a max-content width" },
        { "q2", "60", "Chrome: a percentage gap does not resolve against the content box its layout determined" },
        { "r3", "50x10@130_700", "css-cascade-5 §3.1: a later `grid-column-gap` is not `column-gap` in the cascade" },
        { "s3", "50x10@104_800", "css-cascade-5 §3.1: a later `gap` does not override an earlier `grid-column-gap`" },
        { "t9", "1px_15px", "CSSOM §6.7.2: `gap` and a `column-gap` alias are not composed into one `gap`" },
        { "t10", "2px", "CSS Gaps §2.2: a `gap` declared after a legacy alias does not win the block" },
        { "u3", "100", "css-cascade-5 §7.3.1: `gap: initial` does not reset an earlier `column-gap`" },
        { "v3", "100", "css-cascade-5 §7.3.2: `grid-gap: inherit` does not take the parent's `normal`" },
        { "t11", "initial_initial", "CSSOM §6.6.1: `gap: initial` does not read back as the keyword" },
        { "t12", "inherit", "CSSOM §6.6.1: `grid-gap: inherit` does not read back as `gap`'s keyword" },
        { "w", "true_true_true_true_true_false",
          "css-conditional-3 §7.5: a CSS-wide keyword alone is not a `gap` value, or one beside a gap is" },
    };
    const char *fg_why = NULL; int fg_tt = !!strstr(js, "\"/api/flexgap\"");
    unsigned i;

    fold_row(&fg_tt, &fg_why, fg_tt,
             "NOT REACHED: there is no /api/flexgap record at all, so the document aborted before its fetch");
    for (i = 0; i < COUNTOF(ROWS); i++)
        fold_row(&fg_tt, &fg_why, param_value_is(js, "/api/flexgap", ROWS[i].key, ROWS[i].want), ROWS[i].why);
    const Probe rows[] = {
        { "flex-gap", fg_tt, "/api/flexgap", SESS_EXPLORE, fg_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_flexgap);
