/* css-grid-1 §8 "Placing Grid Items". See grid_placement.h. */
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "core/css/css_computed_value.h"
#include "core/layout/box_subject.h"
#include "core/layout/flex_item.h"
#include "core/layout/flex_line.h"   /* flex_line_order_compare */
#include "core/layout/grid_explicit_tracks.h"
#include "core/layout/grid_placement.h"
#include "core/layout/grid_subgrid.h"
#include "core/layout/layout_job.h"
#include <lexbor/core/base.h>   /* lexbor_realloc: the allocator the engine gives its refusal edge */

lxb_dom_element_t *grid_item_element(lxb_dom_element_t *container, lxb_dom_node_t *item)
{
    DCHECK(item != NULL, "a grid item's element was asked of no item");
    return flex_container_child_is_text(container, item) ? NULL : lxb_dom_interface_element(item);
}

/* css-grid-1 §6 "Grid Items" states css-flexbox-1 §4's rule word for word — "Each in-flow child of a grid container
   becomes a grid item, and each child text sequence is wrapped in an anonymous block container grid item", a
   white-space-only sequence not rendered — and §9 takes an absolutely positioned child out of the grid's layout, as
   §4.1 does a flex container's, so §4's classification answers for a grid. */
lxb_dom_node_t *grid_item_next(lxb_dom_element_t *container, lxb_dom_node_t **c)
{
    while (*c != NULL) {
        lxb_dom_node_t *n = *c;
        FlexItemChildKind kind = flex_item_child_kind(container, n);

        *c = kind == FLEX_ITEM_CHILD_TEXT ? flex_item_text_sequence_end(container, n)
                                          : flex_container_next_child(container, n);
        if (kind != FLEX_ITEM_CHILD_NONE) return n;
    }
    return NULL;
}

/* A line or span's count: "If the <integer> is omitted, it defaults to 1." */
static long gp_count(const CssGridLine *l)
{
    DCHECK(l->math == NULL, "a computed grid line still holds an unresolved math function");
    return l->has_integer ? l->integer : 1;
}

/* One axis of the explicit grid (§7.1 "The Explicit Grid"): its track count, the template whose areas name its
   lines, and the track list whose `<line-names>` name them (NULL for a `none` list), with the areas a subgrid has of its
   parents. */
typedef struct {
    const CssGridTemplateAreas *areas;
    const CssGridTrackList *lines;
    const GridExplicitTracks *tracks;
    bool rows;
    size_t explicit_tracks;
} GpAxis;

static int gp_long_cmp(const void *a, const void *b)
{
    long x = *(const long *)a, y = *(const long *)b;

    return (x > y) - (x < y);
}

/* Every line of the explicit grid named `name`, in line order and each once, as an owned array in `*out`;
   returns how many. A line is named by the track list's §7.2.2 "Naming Grid Lines: the [<custom-ident>*]
   syntax" and by §7.3.2 "Implicitly-Assigned Line Names": "For each named grid area foo, four
   implicitly-assigned line names are created", `foo-start` on its start lines and `foo-end` on its end lines. */
static size_t gp_named_lines(const GpAxis *ax, const char *name, long **out)
{
    size_t i, n = strlen(name), have = 0, cap = (ax->lines ? ax->lines->nnames : 0) + ax->areas->n + ax->tracks->nareas, w;
    long *at = layout_job_scratch_alloc((cap ? cap : 1) * sizeof *at);

    CHECK(at != NULL, "css-grid-1 §8.3: out of memory collecting a grid line's name");
    for (i = 0; ax->lines != NULL && i < ax->lines->nnames; i++)
        if (strcmp(ax->lines->names[i].name, name) == 0) at[have++] = (long)ax->lines->names[i].line;
    for (i = 0; i < ax->areas->n + ax->tracks->nareas; i++) {
        const CssGridArea *own = i < ax->areas->n ? &ax->areas->areas[i] : NULL;
        const GridNamedSpan *up = own == NULL ? &ax->tracks->areas[i - ax->areas->n] : NULL;
        const char *area = own != NULL ? own->name : up->name;
        size_t k = strlen(area);

        if (n == k + 6 && strncmp(name, area, k) == 0 && strcmp(name + k, "-start") == 0)
            at[have++] = (long)(own == NULL ? up->start : ax->rows ? own->row_start : own->col_start);
        else if (n == k + 4 && strncmp(name, area, k) == 0 && strcmp(name + k, "-end") == 0)
            at[have++] = (long)(own == NULL ? up->end : ax->rows ? own->row_end : own->col_end);
    }
    qsort(at, have, sizeof *at, gp_long_cmp);
    for (i = 0, w = 0; i < have; i++)
        if (w == 0 || at[w - 1] != at[i]) at[w++] = at[i];
    *out = at;
    return w;
}

/* `l` as a zero-based line index. A number counts from the explicit grid's start, or "in reverse, starting
   from the end edge of the explicit grid"; with a name, "only lines with that name are counted", and "if not
   enough lines with that name exist, all implicit grid lines are assumed to have that name". A lone
   `<custom-ident>` first matches "a grid line whose line name is <custom-ident>-start (for grid-*-start) /
   <custom-ident>-end (for grid-*-end)". A negative answer is a line before the explicit grid. */
static long gp_line_at(const GpAxis *ax, const CssGridLine *l, bool end_side)
{
    long at, have, *lines, n = gp_count(l);

    DCHECK(l->kind == CSS_GRID_LINE_LINE, "a grid line index was asked of a placement that is not a line");
    if (l->name == NULL) return n > 0 ? n - 1 : (long)ax->explicit_tracks + 1 + n;
    if (css_grid_line_is_custom_ident(l)) {
        size_t k = strlen(l->name);
        char *edge = layout_job_scratch_alloc(k + 7);

        CHECK(edge != NULL, "css-grid-1 §8.3: out of memory naming a grid area's edge");
        memcpy(edge, l->name, k);
        strcpy(edge + k, end_side ? "-end" : "-start");
        have = (long)gp_named_lines(ax, edge, &lines);
        layout_job_scratch_free(edge);
        at = have > 0 ? lines[0] : 0;
        layout_job_scratch_free(lines);
        if (have > 0) return at;
    }
    have = (long)gp_named_lines(ax, l->name, &lines);
    if (n > 0) at = have >= n ? lines[n - 1] : (long)ax->explicit_tracks + (n - have);
    else at = have >= -n ? lines[have + n] : -((-n) - have);
    layout_job_scratch_free(lines);
    return at;
}

/* The line a span `l` reaches from line `from`, endward or startward: "N lines from its opposite edge in the
   corresponding direction", counting only lines of `l->name` when it has one, and assuming "all implicit grid
   lines on the side of the explicit grid corresponding to the search direction" have that name. */
static long gp_span_from(const GpAxis *ax, const CssGridLine *l, long from, bool endward)
{
    long at = 0, have = 0, *lines, want = gp_count(l);
    size_t n, i;

    DCHECK(l->kind == CSS_GRID_LINE_SPAN, "a grid span was asked of a placement that is not a span");
    if (l->name == NULL) return endward ? from + want : from - want;
    n = gp_named_lines(ax, l->name, &lines);
    for (i = 0; i < n && have < want; i++) {
        long x = endward ? lines[i] : lines[n - 1 - i];

        if (endward ? x > from : x < from) { at = x; have++; }
    }
    layout_job_scratch_free(lines);
    if (have >= want) return at;
    if (endward) return (from > (long)ax->explicit_tracks ? from : (long)ax->explicit_tracks) + (want - have);
    return (from < 0 ? from : 0) - (want - have);
}

/* css-grid-2 §9: "each grid item's grid area is clamped to the subgrid's explicit grid (using the same procedure as for clamping
   placement in an overly-large grid)", which cuts an area at the grid's edge and moves one past it into its last track. */
static void gp_clamp(long tracks, long *a, long *b)
{
    if (*a >= tracks) *a = tracks - 1;
    if (*b <= 0) *b = 1;
    if (*a < 0) *a = 0;
    if (*b > tracks) *b = tracks;
    if (*b <= *a) *b = *a + 1;
}

/* One axis's placement: its span, and whether its start track is definite. §8.3.1 "Grid Placement Conflict
   Handling" first: "If the start line is further end-ward than the end line, swap the two lines. If the start
   line is equal to the end line, remove the end line. If the placement contains two spans, remove the one
   contributed by the end grid-placement property. If the placement contains only a span for a named line,
   replace it with a span of 1." A missing span is 1 (§8.5: "if they're not explicitly specified, they default
   to 1"). An anonymous item (`el` NULL) has §8.3's initial `auto` on every side. */
static bool gp_axis_resolve(lxb_dom_element_t *el, const GpAxis *ax, size_t *track, size_t *span)
{
    CssGridLine s, e;
    long a = 0, b = 1, automatic = 1;   /* the grid span of an item whose placement names none */
    bool definite = true;
    char buf[160];

    if (el == NULL) {
        *track = 0;
        *span = 1;
        return false;
    }
    /* §8.3's longhands, which the cascade has already set from §8.4's shorthands (core/css/css_grid_placement.h). */
    s = css_computed_grid_line(el, ax->rows ? CSS_PROPERTY_GRID_ROW_START : CSS_PROPERTY_GRID_COLUMN_START);
    e = css_computed_grid_line(el, ax->rows ? CSS_PROPERTY_GRID_ROW_END : CSS_PROPERTY_GRID_COLUMN_END);
    if (grid_subgrid_parent(el, ax->rows) != NULL) automatic = (long)grid_subgrid_automatic_span(el, ax->rows);
    if (s.kind == CSS_GRID_LINE_SPAN && e.kind == CSS_GRID_LINE_SPAN) e.kind = CSS_GRID_LINE_AUTO;
    if (s.kind == CSS_GRID_LINE_LINE && e.kind == CSS_GRID_LINE_LINE) {
        a = gp_line_at(ax, &s, false);
        b = gp_line_at(ax, &e, true);
        if (a > b) { long t = a; a = b; b = t; }
        if (b == a) b = a + 1;
    } else if (s.kind == CSS_GRID_LINE_LINE) {
        a = gp_line_at(ax, &s, false);
        b = e.kind == CSS_GRID_LINE_SPAN ? gp_span_from(ax, &e, a, true) : a + automatic;
    } else if (e.kind == CSS_GRID_LINE_LINE) {
        b = gp_line_at(ax, &e, true);
        a = s.kind == CSS_GRID_LINE_SPAN ? gp_span_from(ax, &s, b, false) : b - automatic;
    } else {
        const CssGridLine *sp = s.kind == CSS_GRID_LINE_SPAN ? &s : &e;

        definite = false;
        b = sp->kind != CSS_GRID_LINE_SPAN ? automatic : sp->name == NULL ? gp_count(sp) : 1;
    }
    if (ax->tracks->subgrid) gp_clamp((long)ax->explicit_tracks, &a, &b);
    if (definite && a < 0)
        DFAILF("%s is placed before the explicit grid's first line, which css-grid-1 §8.5 meets by adding implicit "
               "tracks at the start. BUILD those tracks", box_subject(el, buf, sizeof buf));
    DCHECK(b > a, "a grid area resolved to no tracks after css-grid-1 §8.3.1's conflict handling");
    *track = definite ? (size_t)a : 0;
    *span = (size_t)(b - a);
    return definite;
}

/* §8.5's grid in the flow's own axes. "This algorithm is written with the assumption that grid-auto-flow has row
   specified. If it is instead set to column, swap all mentions of rows and columns", so the algorithm below
   reads the major axis as the spec's rows (the axis the cursor creates tracks in) and the minor axis as its
   columns (the axis whose count "Determine the columns in the implicit grid" fixes). */
typedef struct {
    size_t major, minor, major_span, minor_span;
    bool   major_def, minor_def;
} GpItem;

/* The occupied cells, a bitmap of `majors` lines of `minors` cells, each dimension growing on demand. A cell
   past either extent is unoccupied. */
typedef struct {
    unsigned char *bits;
    size_t minors, majors;
} GpOccupancy;

/* Whether the area of `ms` major by `ns` minor tracks at (`major`, `minor`) overlaps an occupied cell. */
static bool gp_overlaps(const GpOccupancy *o, size_t major, size_t minor, size_t ms, size_t ns)
{
    size_t r, c;

    for (r = major; r < major + ms && r < o->majors; r++)
        for (c = minor; c < minor + ns && c < o->minors; c++)
            if (o->bits[r * o->minors + c]) return true;
    return false;
}

static void gp_occupy(GpOccupancy *o, size_t major, size_t minor, size_t ms, size_t ns)
{
    size_t r, c;

    if (minor + ns > o->minors) {
        size_t minors = minor + ns > 2 * o->minors ? minor + ns : 2 * o->minors;
        unsigned char *grown = layout_job_scratch_calloc(o->majors ? o->majors * minors : 1, 1);

        CHECK(grown != NULL, "css-grid-1 §8.5: out of memory marking occupied grid cells");
        for (r = 0; r < o->majors; r++) memcpy(grown + r * minors, o->bits + r * o->minors, o->minors);
        layout_job_scratch_free(o->bits);
        o->bits = grown;
        o->minors = minors;
    }
    if (major + ms > o->majors) {
        size_t majors = major + ms > 2 * o->majors ? major + ms : 2 * o->majors;
        unsigned char *grown = layout_job_scratch_realloc(o->bits, majors * o->minors);

        CHECK(grown != NULL, "css-grid-1 §8.5: out of memory marking occupied grid cells");
        memset(grown + o->majors * o->minors, 0, (majors - o->majors) * o->minors);
        o->bits = grown;
        o->majors = majors;
    }
    for (r = major; r < major + ms; r++)
        for (c = minor; c < minor + ns; c++) o->bits[r * o->minors + c] = 1;
}

/* The earliest minor line from `from` at which `it`'s area, at its definite major position, overlaps no occupied
   cell. The search is not bounded by the implicit grid's minor tracks: §8.5's "Determine the columns in the
   implicit grid" runs after this step and counts "items positioned in the previous step". */
static size_t gp_first_free_minor(const GpOccupancy *o, const GpItem *it, size_t from)
{
    size_t c;

    for (c = from; gp_overlaps(o, it->major, c, it->major_span, it->minor_span); c++) {}
    return c;
}

void grid_placement_free(GridPlacement *p)
{
    DCHECK(p != NULL, "a grid placement was released with no placement");
    layout_job_scratch_free(p->cells);
    p->cells = NULL;
    p->n = 0;
}

/* §7.1: "The size of the explicit grid is determined by the larger of the number of rows/columns defined by
   grid-template-areas and the number of rows/columns sized by grid-template-rows/grid-template-columns." */
static size_t gp_explicit_tracks(lxb_dom_element_t *container, const CssGridTemplateAreas *areas, bool rows,
                                 bool intrinsic, GridExplicitTracks *t)
{
    size_t n = 0, from_areas = rows ? areas->rows : areas->columns;

    if (grid_explicit_tracks(container, rows, intrinsic, t)) n = t->list.n;
    if (t->subgrid) return n;
    return n > from_areas ? n : from_areas;
}

static void gp_areas_release(void *areas)
{
    css_grid_template_areas_free(areas);
}

static void gp_tracks_release(void *tracks)
{
    grid_explicit_tracks_free(tracks);
}

/* An item by its `order` and its place among the container's items in document order. */
typedef struct { long order; size_t at; } GpOrdered;

static int gp_order_compare(const void *a, const void *b)
{
    const GpOrdered *x = a, *y = b;

    return flex_line_order_compare(x->order, x->at, y->order, y->at);
}

void grid_placement_run(lxb_dom_element_t *container, bool intrinsic, bool as_if_empty, GridPlacement *out)
{
    lxb_dom_node_t *c;
    CssGridTemplateAreas areas;
    CssGridAutoFlow flow;
    GpAxis row_axis, col_axis;
    GridExplicitTracks row_tracks, col_tracks;
    LayoutJobHold held_areas, held_tracks;
    size_t n = 0, cap = 0, i, explicit_columns, explicit_rows, minors, majors;
    size_t cursor_major = 0, cursor_minor = 0, *lock_cursor = NULL, lock_cursors = 0;
    lxb_dom_node_t **items = NULL, *item;
    GpItem *it;
    GpOrdered *seq;
    GpOccupancy o = { NULL, 0, 0 };

    DCHECK(out != NULL, "a grid was placed with nowhere to put it");
    /* The items first, whose styles may have to be asked for the current sizing context, while nothing is held. An empty run's
       sequence is not read, as its styles were not asked (grid_track_question_run). */
    c = as_if_empty ? NULL : flex_container_first_child(container);
    while ((item = grid_item_next(container, &c)) != NULL) {
        if (n == cap) {
            lxb_dom_node_t **grown = layout_job_scratch_realloc(items, (cap = cap ? 2 * cap : 8) * sizeof *grown);

            CHECK(grown != NULL, "css-grid-1 §8.5: out of memory listing grid items");
            items = grown;
        }
        items[n++] = item;
    }
    flow = css_computed_grid_auto_flow(container);
    (void)css_computed_grid_template_areas(container, &areas);
    layout_job_hold_begin(&held_areas, gp_areas_release, &areas);
    explicit_columns = gp_explicit_tracks(container, &areas, false, intrinsic, &col_tracks);
    layout_job_hold_begin(&held_tracks, gp_tracks_release, &col_tracks);
    explicit_rows = gp_explicit_tracks(container, &areas, true, intrinsic, &row_tracks);
    layout_job_hold_end(&held_tracks);
    layout_job_hold_end(&held_areas);
    row_axis.areas = col_axis.areas = &areas;
    row_axis.lines = &row_tracks.list;
    col_axis.lines = &col_tracks.list;
    row_axis.tracks = &row_tracks;
    col_axis.tracks = &col_tracks;
    row_axis.rows = true;
    col_axis.rows = false;
    row_axis.explicit_tracks = explicit_rows;
    col_axis.explicit_tracks = explicit_columns;
    out->cells = layout_job_scratch_calloc(n ? n : 1, sizeof *out->cells);
    it = layout_job_scratch_calloc(n ? n : 1, sizeof *it);
    seq = layout_job_scratch_calloc(n ? n : 1, sizeof *seq);
    CHECK(out->cells && it && seq, "css-grid-1 §8.5: out of memory placing grid items");
    for (i = 0; i < n; i++) {
        lxb_dom_element_t *el = grid_item_element(container, items[i]);

        seq[i] = (GpOrdered){ el != NULL ? flex_item_order(el) : 0, i };
    }
    qsort(seq, n, sizeof *seq, gp_order_compare);
    /* Item `i` of the steps below is the `i`th in order-modified document order. */
    for (i = 0; i < n; i++) {
        lxb_dom_element_t *el = grid_item_element(container, items[seq[i].at]);
        bool row_def, col_def;
        size_t row_at, col_at, rs, cs;

        row_def = gp_axis_resolve(el, &row_axis, &row_at, &rs);
        col_def = gp_axis_resolve(el, &col_axis, &col_at, &cs);
        it[i].major_def = flow.column ? col_def : row_def;
        it[i].minor_def = flow.column ? row_def : col_def;
        it[i].major = flow.column ? col_at : row_at;
        it[i].minor = flow.column ? row_at : col_at;
        it[i].major_span = flow.column ? cs : rs;
        it[i].minor_span = flow.column ? rs : cs;
    }
    /* "Position anything that's not auto-positioned." */
    for (i = 0; i < n; i++)
        if (it[i].major_def && it[i].minor_def)
            gp_occupy(&o, it[i].major, it[i].minor, it[i].major_span, it[i].minor_span);
    /* "Process the items locked to a given row": sparse packing takes the earliest minor line that overlaps no
       occupied cell "and that is past any grid items previously placed in this row by this step"; dense
       packing drops the second condition. */
    for (i = 0; i < n; i++) {
        size_t from = 0;

        if (!it[i].major_def || it[i].minor_def) continue;
        if (!flow.dense) {
            if (it[i].major >= lock_cursors) {
                size_t want = it[i].major + 1;
                size_t *grown = layout_job_scratch_realloc(lock_cursor, want * sizeof *grown);

                CHECK(grown != NULL, "css-grid-1 §8.5: out of memory holding per-row cursors");
                memset(grown + lock_cursors, 0, (want - lock_cursors) * sizeof *grown);
                lock_cursor = grown;
                lock_cursors = want;
            }
            from = lock_cursor[it[i].major];
        }
        it[i].minor = gp_first_free_minor(&o, &it[i], from);
        it[i].minor_def = true;
        if (!flow.dense) lock_cursor[it[i].major] = it[i].minor + it[i].minor_span;
        gp_occupy(&o, it[i].major, it[i].minor, it[i].major_span, it[i].minor_span);
    }
    /* "Determine the columns in the implicit grid": the explicit grid's, then "among all the items with a
       definite column position (explicitly positioned items, items positioned in the previous step, and items
       not yet positioned but with a definite column) add columns ... as necessary to accommodate those items",
       and "if the largest column span among all the items without a definite column position is larger than
       the width of the implicit grid, add columns to the end of the implicit grid to accommodate that column
       span". */
    minors = flow.column ? explicit_rows : explicit_columns;
    for (i = 0; i < n; i++)
        if (it[i].minor_def && it[i].minor + it[i].minor_span > minors) minors = it[i].minor + it[i].minor_span;
    for (i = 0; i < n; i++)
        if (!it[i].minor_def && it[i].minor_span > minors) minors = it[i].minor_span;
    /* "Position the remaining grid items", the cursor starting at "the start-most row and column lines in the
       implicit grid". Dense packing returns it there for every item. */
    for (i = 0; i < n; i++) {
        if (it[i].major_def) continue;
        if (flow.dense) cursor_major = cursor_minor = 0;
        if (it[i].minor_def) {
            /* Sparse: "Set the column position of the cursor to the grid item's column-start line. If this is
               less than the previous column position of the cursor, increment the row position by 1." Both:
               "Increment the cursor's row position until a value is found where the grid item does not overlap
               any occupied grid cells". */
            if (!flow.dense && it[i].minor < cursor_minor) cursor_major++;
            cursor_minor = it[i].minor;
            while (gp_overlaps(&o, cursor_major, cursor_minor, it[i].major_span, it[i].minor_span)) cursor_major++;
        } else {
            /* "Increment the column position of the auto-placement cursor until either this item's grid area
               does not overlap any occupied grid cells, or the cursor's column position, plus the item's column
               span, overflow the number of columns in the implicit grid … Otherwise, increment the auto-placement
               cursor's row position …, set its column position to the start-most column line". */
            while (cursor_minor + it[i].minor_span > minors ||
                   gp_overlaps(&o, cursor_major, cursor_minor, it[i].major_span, it[i].minor_span)) {
                if (cursor_minor + it[i].minor_span > minors) { cursor_major++; cursor_minor = 0; }
                else cursor_minor++;
            }
            it[i].minor = cursor_minor;
            it[i].minor_def = true;
        }
        it[i].major = cursor_major;
        it[i].major_def = true;
        gp_occupy(&o, it[i].major, it[i].minor, it[i].major_span, it[i].minor_span);
    }
    majors = flow.column ? explicit_columns : explicit_rows;
    for (i = 0; i < n; i++) {
        DCHECK(it[i].major_def && it[i].minor_def && it[i].minor + it[i].minor_span <= minors,
               "css-grid-1 §8.5 left a grid item unplaced or past the implicit grid's minor tracks");
        if ((flow.column ? &col_tracks : &row_tracks)->subgrid) {
            long a = (long)it[i].major, b = a + (long)it[i].major_span;

            gp_clamp((long)majors, &a, &b);
            it[i].major = (size_t)a;
            it[i].major_span = (size_t)(b - a);
        }
        if (it[i].major + it[i].major_span > majors) majors = it[i].major + it[i].major_span;
        out->cells[seq[i].at] = flow.column
            ? (GridCell){ it[i].minor, it[i].major, it[i].minor_span, it[i].major_span }
            : (GridCell){ it[i].major, it[i].minor, it[i].major_span, it[i].minor_span };
    }
    out->n = n;
    out->columns = flow.column ? majors : minors;
    out->rows = flow.column ? minors : majors;
    layout_job_scratch_free(items);
    layout_job_scratch_free(it);
    layout_job_scratch_free(seq);
    layout_job_scratch_free(lock_cursor);
    layout_job_scratch_free(o.bits);
    grid_explicit_tracks_free(&row_tracks);
    grid_explicit_tracks_free(&col_tracks);
    css_grid_template_areas_free(&areas);
}
