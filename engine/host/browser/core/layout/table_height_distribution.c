/* css-tables-3 §3.10.5 "Distribution algorithm" as Chrome partitions it. See table_height_distribution.h. */
#include <stdbool.h>
#include <stddef.h>
#include <stdlib.h>

#include <lexbor/dom/dom.h>

#include "check.h"
#include "core/css/css_computed_value.h"
#include "core/css/css_length.h"
#include "core/layout/table_grid.h"
#include "core/layout/table_height_distribution.h"
#include "core/layout/layout_job.h"
#include <lexbor/core/base.h>   /* lexbor_malloc: the allocator the engine gives its refusal edge */

/* What one row or row group's `height` makes of it: constrained by a length or a percentage, and that percentage.
   A `calc()` is neither, as in Chrome's Length (`IsFixed`, `IsPercent`). */
typedef struct {
    bool   constrained;
    bool   has_pct;
    bool   spans_start;   /* a row in which a cell over several rows starts */
    double pct;
} ThdTrack;

static void thd_track_read(lxb_dom_element_t *el, ThdTrack *t)
{
    CssLength h;

    if (el == NULL) return;
    h = css_computed_length(el, "height");
    if (h.kind == CSS_LENGTH_ABSOLUTE) t->constrained = true;
    if (h.kind != CSS_LENGTH_PERCENTAGE) return;
    t->constrained = true;
    t->pct = t->has_pct && t->pct > h.pct ? t->pct : h.pct;
    t->has_pct = true;
}

/* `a * b / c`, Chrome's LayoutUnit::MulDiv, over a divisor its caller has shown positive. */
static CssPx thd_mul_div(CssPx a, CssPx b, CssPx c)
{
    DCHECK(c.px > 0.0, "a table height share was taken over a non-positive total");
    return css_px_div(css_px_mul(a, b), c);
}

/* A percentage row's growth still owed: its percentage of `basis` less its height, floored at zero. */
static CssPx thd_deficit(const ThdTrack *t, CssPx row, CssPx basis)
{
    return css_px_max(css_px_sub(css_px_scale(basis, t->pct / 100.0), row), css_px(0.0));
}

/* `share` over the members `idx` of `rows` in proportion to `weight[i]` of `total` (equally when `weight` is
   NULL), the last member taking what rounding leaves, as Chrome's loops do. */
static void thd_spread(CssPx *rows, const size_t *idx, size_t n, CssPx share, const CssPx *weight, CssPx total)
{
    CssPx left = share;
    size_t k;

    DCHECK(n > 0, "a table height share was spread over no rows");
    for (k = 0; k < n; k++) {
        CssPx d = weight == NULL ? css_px_scale(share, 1.0 / (double)n) : thd_mul_div(share, weight[idx[k]], total);

        rows[idx[k]] = css_px_add(rows[idx[k]], d);
        left = css_px_sub(left, d);
    }
    rows[idx[n - 1]] = css_px_add(rows[idx[n - 1]], left);
}

/* DistributeExcessBlockSizeToRows over the `n` rows from `first`, whose group is now `desired` tall: percentage
   rows toward their percentage of it, then unconstrained non-empty rows in proportion to their heights, else
   empty rows equally where every non-empty row is constrained (the unconstrained ones among them, where there
   are), else every non-empty row in proportion. `t` holds each row's facts, percentages already capped.
   For a cell over several rows (`spanning`) a percentage has no basis and constrains nothing, the rows after the first
   in which another such cell starts grow first, equally, and rows that are all empty give it all to the last. */
static void thd_rows(CssPx *rows, const ThdTrack *t, size_t first, size_t n, CssPx spacing, CssPx desired, bool spanning)
{
    size_t *pct = layout_job_scratch_alloc(5 * n * sizeof *pct), *free_ne = pct + n, *empty = free_ne + n, *ne = empty + n;
    size_t *starts = ne + n, nstarts = 0;
    size_t npct = 0, nfree_ne = 0, nempty = 0, nfree_empty = 0, nne = 0, nfixed_ne = 0, i;
    CssPx total = css_px(0.0), owed = css_px(0.0), free_total = css_px(0.0), room, *weight = rows;

    CHECK(pct != NULL, "out of memory sorting a table's rows for height distribution");
    for (i = first; i < first + n; i++) {
        bool is_empty = rows[i].px == 0.0, constrained = t[i].constrained && !(spanning && t[i].has_pct);

        total = css_px_add(total, rows[i]);
        if (spanning && i != first && t[i].spans_start) starts[nstarts++] = i;
        if (!spanning && t[i].has_pct && t[i].pct != 0.0 && thd_deficit(&t[i], rows[i], desired).px > 0.0) {
            owed = css_px_add(owed, thd_deficit(&t[i], rows[i], desired));
            pct[npct++] = i;
            is_empty = false;
        }
        if (is_empty) {
            empty[nempty++] = i;
            if (!constrained) nfree_empty++;
        } else {
            ne[nne++] = i;
            if (constrained) nfixed_ne++;
            else { free_ne[nfree_ne++] = i; free_total = css_px_add(free_total, rows[i]); }
        }
    }
    room = css_px_sub(css_px_sub(desired, css_px_scale(spacing, (double)(n - 1))), total);
    if (room.px > 0.0 && npct > 0) {
        CssPx give = css_px_min(owed, room), *d = layout_job_scratch_alloc(npct * sizeof *d);
        size_t k;

        CHECK(d != NULL, "out of memory holding a table's percentage row growth");
        for (k = 0; k < npct; k++) d[k] = thd_mul_div(give, thd_deficit(&t[pct[k]], rows[pct[k]], desired), owed);
        for (k = 0; k < npct; k++) { rows[pct[k]] = css_px_add(rows[pct[k]], d[k]); total = css_px_add(total, d[k]); }
        for (k = 0; k < npct; k++) give = css_px_sub(give, d[k]);
        rows[pct[npct - 1]] = css_px_add(rows[pct[npct - 1]], give);
        total = css_px_add(total, give);
        room = css_px_sub(css_px_sub(desired, css_px_scale(spacing, (double)(n - 1))), total);
        layout_job_scratch_free(d);
    }
    if (room.px > 0.0) {
        if (nstarts > 0) {
            thd_spread(rows, starts, nstarts, room, NULL, css_px(0.0));
        } else if (nfree_ne > 0) {
            thd_spread(rows, free_ne, nfree_ne, room, weight, free_total);
        } else if (spanning && nempty == n) {
            thd_spread(rows, &empty[n - 1], 1, room, NULL, css_px(0.0));
        } else if (!spanning && nempty > 0 && (nempty == n || nempty + nfixed_ne == n)) {
            size_t k, m = 0;

            /* The unconstrained empty rows where there are any, else every empty row. */
            for (k = 0; k < nempty; k++)
                if (nfree_empty == 0 || !t[empty[k]].constrained) empty[m++] = empty[k];
            thd_spread(rows, empty, m, room, NULL, css_px(0.0));
        } else {
            thd_spread(rows, ne, nne, room, weight, total);
        }
    }
    layout_job_scratch_free(pct);
}

/* Whether row group `g` of `grid` is a body group: not the rendered header (CSS 2.1 §17.2 displays "only the
   first" header group, before every other row) nor the rendered footer, which the grid's display order puts
   first and last. Table-parented rows are Chrome's anonymous body. */
static bool thd_is_body(const TableGrid *grid, size_t g)
{
    lxb_dom_element_t *el = grid->groups[g].element;

    if (el == NULL) return true;
    if (g == 0 && css_computed_display_is(el, CSS_KEYWORD_TABLE_HEADER_GROUP)) return false;
    return !(g == grid->ngroups - 1 && css_computed_display_is(el, CSS_KEYWORD_TABLE_FOOTER_GROUP));
}

/* One row group's facts and height, the rows it holds plus the spacing between them. */
typedef struct {
    ThdTrack track;
    bool     body;
    bool     grown;
    CssPx    size;
} ThdGroup;

/* A percentage group's target: its percentage of `room`, or its height where that is more. */
static CssPx thd_group_pct_size(const ThdGroup *s, CssPx room)
{
    return css_px_max(s->size, css_px_scale(room, s->track.pct / 100.0));
}

/* DistributeTableBlockSizeToSections: the groups' share of `content` less the spacing around and between them.
   Percentage groups grow toward their targets in proportion to what each lacks; the rest goes to one class in
   proportion to height (equally where they are all empty): the body groups where any exist, else every group,
   and within that the auto groups, else the fixed ones, else the percentage ones. */
static void thd_groups(ThdGroup *s, size_t ns, CssPx content, CssPx spacing)
{
    CssPx room = css_px_max(css_px_sub(content, css_px_scale(spacing, (double)(ns + 1))), css_px(0.0));
    CssPx min_guess = css_px(0.0), pct_guess = css_px(0.0), cls_size = css_px(0.0), left;
    size_t *grow = layout_job_scratch_alloc(ns * sizeof *grow), ngrow = 0, i;
    bool any_body = false, any_pct = false;
    int cls;

    CHECK(grow != NULL, "out of memory sorting a table's row groups for height distribution");
    for (i = 0; i < ns; i++) {
        min_guess = css_px_add(min_guess, s[i].size);
        pct_guess = css_px_add(pct_guess, s[i].track.has_pct ? thd_group_pct_size(&s[i], room) : s[i].size);
        any_body |= s[i].body;
        any_pct |= s[i].track.has_pct;
    }
    if (room.px <= min_guess.px) {
        layout_job_scratch_free(grow);
        return;
    }
    if (any_pct && pct_guess.px > min_guess.px) {
        CssPx give = css_px_sub(css_px_min(pct_guess, room), min_guess), lacks = css_px_sub(pct_guess, min_guess);
        size_t last = ns;

        left = give;
        for (i = 0; i < ns; i++) {
            CssPx d;

            if (!s[i].track.has_pct) continue;
            d = thd_mul_div(give, css_px_sub(thd_group_pct_size(&s[i], room), s[i].size), lacks);
            s[i].size = css_px_add(s[i].size, d);
            s[i].grown = true;
            left = css_px_sub(left, d);
            last = i;
        }
        s[last].size = css_px_add(s[last].size, left);
        min_guess = css_px_add(min_guess, give);
    }
    /* Class 0 is auto, 1 fixed, 2 percentage; the first class with a member among the eligible groups grows. */
    for (cls = 0; cls < 3 && ngrow == 0; cls++)
        for (i = 0; i < ns; i++) {
            int c = s[i].track.has_pct ? 2 : s[i].track.constrained ? 1 : 0;

            if (c != cls || (any_body && !s[i].body)) continue;
            grow[ngrow++] = i;
            cls_size = css_px_add(cls_size, s[i].size);
        }
    DCHECK(ngrow > 0, "no row group of a table was eligible for its height distribution");
    left = css_px_sub(room, min_guess);
    if (left.px > 0.0) {
        CssPx share = left;

        for (i = 0; i < ngrow; i++) {
            CssPx d = cls_size.px > 0.0 ? thd_mul_div(share, s[grow[i]].size, cls_size)
                                        : css_px_scale(share, 1.0 / (double)ngrow);

            s[grow[i]].size = css_px_add(s[grow[i]].size, d);
            s[grow[i]].grown = true;
            left = css_px_sub(left, d);
        }
        s[grow[ngrow - 1]].size = css_px_add(s[grow[ngrow - 1]].size, left);
    }
    layout_job_scratch_free(grow);
}

/* Every row's facts, a newly allocated scratch: its own `height` and those of the cells it anchors that span no other
   row, the percentages of one group's rows capped to sum to at most 100, in order. */
static ThdTrack *thd_row_tracks(const TableGrid *grid)
{
    ThdTrack *t = layout_job_scratch_calloc(grid->nrows, sizeof *t);
    size_t g, r, i;

    CHECK(t != NULL, "out of memory holding a table's row facts for height distribution");
    for (r = 0; r < grid->nrows; r++) thd_track_read(grid->rows[r], &t[r]);
    for (i = 0; i < grid->ncells; i++) {
        ThdTrack *row = &t[grid->cells[i].row];

        if (grid->cells[i].rowspan == 1) thd_track_read(grid->cells[i].box.element, row);
        else row->spans_start = true;
    }
    for (g = 0; g < grid->ngroups; g++) {
        const TableGridRowGroup *run = &grid->groups[g];
        double pct_total = 0.0;

        for (r = run->first; r < run->first + run->nrows; r++) {
            if (!t[r].has_pct) continue;
            t[r].pct = t[r].pct < 100.0 - pct_total ? t[r].pct : 100.0 - pct_total;
            pct_total += t[r].pct;
        }
    }
    return t;
}

/* RowspanCell's order: over the same rows the taller cell, of one inside the other the inner, else the upper. */
static bool thd_spans_before(const TableGridCell *a, CssPx a_need, const TableGridCell *b, CssPx b_need)
{
    bool a_in_b = a->row >= b->row && a->row + a->rowspan <= b->row + b->rowspan;
    bool b_in_a = b->row >= a->row && b->row + b->rowspan <= a->row + a->rowspan;

    if (a_in_b && b_in_a) return a_need.px > b_need.px;
    if (a_in_b || b_in_a) return a_in_b;
    return a->row < b->row;
}

void table_height_distribute_groups(const TableGrid *grid, CssPx spacing, const CssPx *need, CssPx *rows)
{
    ThdTrack *t;
    size_t *order, n = 0, i, k, g;

    if (grid->nrows == 0) return;
    DCHECK(rows != NULL, "a table's row groups were given their heights with no row heights");
    t = thd_row_tracks(grid);
    order = layout_job_scratch_alloc((grid->ncells + 1) * sizeof *order);
    CHECK(order != NULL, "out of memory ordering a table's cells that span several rows");
    /* A stable insertion, as std::stable_sort keeps the grid's order among equals. */
    for (i = 0; i < grid->ncells; i++) {
        if (grid->cells[i].rowspan == 1) continue;
        DCHECK(need != NULL, "a cell spans several rows and no least height was given for it");
        for (k = n++; k > 0 && thd_spans_before(&grid->cells[i], need[i], &grid->cells[order[k - 1]], need[order[k - 1]]);
             k--)
            order[k] = order[k - 1];
        order[k] = i;
    }
    for (k = 0; k < n; k++) {
        const TableGridCell *c = &grid->cells[order[k]];

        thd_rows(rows, t, c->row, c->rowspan, spacing, need[order[k]], true);
    }
    for (g = 0; g < grid->ngroups; g++) {
        const TableGridRowGroup *run = &grid->groups[g];
        CssLength h;

        if (run->element == NULL) continue;
        h = css_computed_length(run->element, "height");
        if (h.kind == CSS_LENGTH_ABSOLUTE) thd_rows(rows, t, run->first, run->nrows, spacing, h.px, false);
    }
    layout_job_scratch_free(order);
    layout_job_scratch_free(t);
}

void table_height_distribute(TableRef table, const TableGrid *grid, CssPx spacing, CssPx content, CssPx *rows)
{
    ThdTrack *t;
    ThdGroup *s;
    size_t g, r;

    DCHECK(grid != NULL && table_ref_same(grid->table, table) && (rows != NULL || grid->nrows == 0),
           "a table's height was distributed over a grid that is not its own, or with no row heights");
    if (grid->nrows == 0) return;
    t = thd_row_tracks(grid);
    s = layout_job_scratch_calloc(grid->ngroups, sizeof *s);
    CHECK(s != NULL, "out of memory holding a table's row group facts for height distribution");
    for (g = 0; g < grid->ngroups; g++) {
        const TableGridRowGroup *run = &grid->groups[g];

        thd_track_read(run->element, &s[g].track);
        s[g].body = thd_is_body(grid, g);
        s[g].size = css_px_scale(spacing, (double)(run->nrows - 1));
        for (r = run->first; r < run->first + run->nrows; r++) s[g].size = css_px_add(s[g].size, rows[r]);
    }
    thd_groups(s, grid->ngroups, content, spacing);
    for (g = 0; g < grid->ngroups; g++)
        if (s[g].grown) thd_rows(rows, t, grid->groups[g].first, grid->groups[g].nrows, spacing, s[g].size, false);
    layout_job_scratch_free(t);
    layout_job_scratch_free(s);
}
