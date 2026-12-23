/* See table_border_paint.h. */
#include "core/paint/table_border_paint.h"

#include <math.h>
#include <string.h>

#include "check.h"
#include "core/css/css_color.h"
#include "core/css/css_computed_value.h"
#include "core/paint/box_paint.h"

/* The table, with the edge that runs along each axis answered in one shape: `vertical` picks the lines. */
typedef struct {
    const TableCollapsedBorders *b;
    const double *x, *y;
    DisplayList *out;
} TbpTable;

static const TableCollapsedBorder TBP_NONE = { { 0.0, CSS_ENV_NONE, NULL }, NULL, 0 };

/* The edge of line `line` across band `band`, a row for a vertical line and a column for a horizontal one. No border outside the
   grid. */
static const TableCollapsedBorder *tbp_edge(const TbpTable *t, bool vertical, ptrdiff_t line, ptrdiff_t band)
{
    const ptrdiff_t lines = (ptrdiff_t)(vertical ? t->b->ncols : t->b->nrows) + 1;
    const ptrdiff_t bands = (ptrdiff_t)(vertical ? t->b->nrows : t->b->ncols);

    if (line < 0 || line >= lines || band < 0 || band >= bands) return &TBP_NONE;
    return vertical ? &t->b->vertical[band * lines + line] : &t->b->horizontal[line * bands + band];
}

static bool tbp_same(const TableCollapsedBorder *p, const TableCollapsedBorder *q)
{
    return p->el != NULL && p->el == q->el && p->side == q->side;
}

/* How far a border along an axis reaches past the joint at its end `band` (its own band is `band - 1` or `band`, `own`) on line
   `line`: half the widest crossing border where it, or the border it goes on as, is the widest there, and less by that where
   the crossing one takes the joint. */
static double tbp_reach(const TbpTable *t, bool vertical, ptrdiff_t line, ptrdiff_t band, const TableCollapsedBorder *own,
                        const TableCollapsedBorder *beyond)
{
    const TableCollapsedBorder *before = tbp_edge(t, !vertical, band, line - 1), *after = tbp_edge(t, !vertical, band, line);
    const double cross = fmax(before->width.px, after->width.px), along = fmax(own->width.px, beyond->width.px);

    /* Of borders of one width the horizontal one takes the joint. */
    return (vertical ? along > cross : along >= cross) && own->width.px >= beyond->width.px ? cross / 2.0 : -cross / 2.0;
}

/* One border from `from` to `to` along its axis, centred on `at`. */
static bool tbp_mark(const TbpTable *t, bool vertical, double at, double from, double to, const TableCollapsedBorder *e)
{
    static const char *const COLORS[4] = { "border-top-color", "border-right-color", "border-bottom-color",
                                           "border-left-color" };
    const double w = e->width.px, start = at - w / 2.0;
    const int side = vertical ? 3 : 0;
    DisplayMark m;

    if (!(to > from)) return true;
    memset(&m, 0, sizeof m);
    m.kind = DISPLAY_MARK_BORDER;
    m.whole_px = 1;
    m.rect[0] = display_px(css_px(vertical ? start : from));
    m.rect[1] = display_px(css_px(vertical ? from : start));
    m.rect[2] = display_px(css_px(vertical ? w : to - from));
    m.rect[3] = display_px(css_px(vertical ? to - from : w));
    m.side[side].width = display_px(css_px(w));
    m.side[side].style = box_paint_border_style(e->el, e->side);
    /* CSS 2.1 §17.6.3 "Border styles": in the collapsing border model 'inset' is "drawn the same as 'ridge'" and 'outset'
       "drawn the same as 'groove'". */
    if (m.side[side].style == DISPLAY_BORDER_STYLE_INSET) m.side[side].style = DISPLAY_BORDER_STYLE_RIDGE;
    if (m.side[side].style == DISPLAY_BORDER_STYLE_OUTSET) m.side[side].style = DISPLAY_BORDER_STYLE_GROOVE;
    if (!css_used_color(e->el, COLORS[e->side], &m.side[side].color)) return false;
    display_list_append(t->out, &m);
    return true;
}

/* Every border along one axis, each run of one border over several bands as one mark, so its dashes go on across them. */
static bool tbp_axis(const TbpTable *t, bool vertical)
{
    const ptrdiff_t lines = (ptrdiff_t)(vertical ? t->b->ncols : t->b->nrows) + 1;
    const ptrdiff_t bands = (ptrdiff_t)(vertical ? t->b->nrows : t->b->ncols);
    const double *across = vertical ? t->x : t->y, *along = vertical ? t->y : t->x;

    for (ptrdiff_t line = 0; line < lines; line++)
        for (ptrdiff_t band = 0; band < bands; band++) {
            const TableCollapsedBorder *e = tbp_edge(t, vertical, line, band);
            const ptrdiff_t first = band;
            double from, to, before, after;

            if (e->el == NULL) continue;
            while (tbp_same(e, tbp_edge(t, vertical, line, band + 1)) &&
                   tbp_reach(t, vertical, line, band + 1, e, e) >= 0.0)
                band++;
            before = tbp_reach(t, vertical, line, first, e, tbp_edge(t, vertical, line, first - 1));
            after = tbp_reach(t, vertical, line, band + 1, e, tbp_edge(t, vertical, line, band + 1));
            from = along[first];
            to = along[band + 1];
            if (from <= to) {
                from -= before;
                to += after;
            } else {
                double end = from + before;

                from = to - after;
                to = end;
            }
            if (!tbp_mark(t, vertical, across[line], from, to, e)) return false;
        }
    return true;
}

bool table_border_paint(const TableCollapsedBorders *b, const double *x, const double *y, DisplayList *out)
{
    const TbpTable t = { b, x, y, out };

    DCHECK(b != NULL && x != NULL && y != NULL && out != NULL, "a table's collapsed borders were painted with an operand missing");
    return tbp_axis(&t, true) && tbp_axis(&t, false);
}
