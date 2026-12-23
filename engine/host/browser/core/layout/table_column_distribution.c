/* css-tables-3 §3.9.3 "Distribution algorithm". See table_column_distribution.h. */
#include "core/layout/table_column_distribution.h"

#include "check.h"

/* The four guesses, in the order they grow. */
typedef enum { TCD_MIN = 0, TCD_PERCENTAGE, TCD_SPECIFIED, TCD_MAX, TCD_GUESSES } TcdGuess;

/* Which guess raises the column above its minimum. */
static TcdGuess tcd_group(const TableColumnWidth *c)
{
    return c->has_percent ? TCD_PERCENTAGE : c->constrained ? TCD_SPECIFIED : TCD_MAX;
}

/* The column's width from its group's guess on: "the larger of" its percentage of the target "and its min-content width",
   or its maximum. */
static CssPx tcd_raised(const TableColumnWidth *c, CssPx target)
{
    return c->has_percent ? css_px_max(c->min, css_px_scale(target, c->percent / 100.0)) : c->max;
}

/* `share` of `whole` by `weight` out of `total`, or an equal one of `count` where nothing weighs. */
static CssPx tcd_share(CssPx whole, CssPx weight, CssPx total, size_t count)
{
    return total.px > 0.0 ? css_px_mul(weight, css_px_div(whole, total)) : css_px_scale(whole, 1.0 / (double)count);
}

void table_column_distribute(const TableColumnWidth *cols, size_t n, CssPx target, bool grows_constrained, CssPx *out)
{
    CssPx increase[TCD_GUESSES] = { css_px(0), css_px(0), css_px(0), css_px(0) }, weight[TCD_GUESSES] = { css_px(0), css_px(0),
                                                                                                        css_px(0), css_px(0) };
    CssPx guess = css_px(0), left;
    size_t count[TCD_GUESSES] = { 0 }, i;
    TcdGuess at, grows;

    DCHECK(cols != NULL && out != NULL && n > 0, "a table's columns were distributed over with no column or nowhere to answer");
    for (i = 0; i < n; i++) {
        TcdGuess g = tcd_group(&cols[i]);

        DCHECK(cols[i].min.px >= 0.0 && cols[i].max.px >= cols[i].min.px, "a table column's constraints are negative or crossed");
        out[i] = cols[i].min;
        guess = css_px_add(guess, cols[i].min);
        if (cols[i].empty) continue;
        count[g]++;
        increase[g] = css_px_add(increase[g], css_px_sub(tcd_raised(&cols[i], target), cols[i].min));
        weight[g] = css_px_add(weight[g], cols[i].has_percent ? css_px(cols[i].percent) : cols[i].max);
    }
    left = css_px_sub(target, guess);
    for (at = TCD_PERCENTAGE; at < TCD_GUESSES && left.px > 0.0; at++) {
        bool whole = left.px >= increase[at].px;

        for (i = 0; i < n; i++) {
            CssPx up = css_px_sub(tcd_raised(&cols[i], target), cols[i].min);

            if (cols[i].empty || tcd_group(&cols[i]) != at || up.px <= 0.0) continue;
            out[i] = css_px_add(cols[i].min, whole ? up : tcd_share(left, up, increase[at], count[at]));
        }
        left = whole ? css_px_sub(left, increase[at]) : css_px(0);
    }
    if (left.px <= 0.0) return;
    grows = count[TCD_MAX] != 0 ? TCD_MAX : count[TCD_SPECIFIED] != 0 ? TCD_SPECIFIED : TCD_PERCENTAGE;
    if (grows == TCD_SPECIFIED && !grows_constrained) return;
    for (i = 0; i < n; i++)
        if (!cols[i].empty && tcd_group(&cols[i]) == grows)
            out[i] = css_px_add(out[i], tcd_share(left, grows == TCD_PERCENTAGE ? css_px(cols[i].percent) : cols[i].max,
                                                  weight[grows], count[grows]));
}
