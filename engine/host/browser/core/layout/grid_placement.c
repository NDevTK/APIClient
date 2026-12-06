/* css-grid-1 §8 "Placing Grid Items". See grid_placement.h. */
#include <ctype.h>
#include <stdlib.h>
#include <string.h>
#include <strings.h>

#include <lexbor/css/syntax/tokenizer.h>

#include "check.h"
#include "core/css/css_computed_value.h"
#include "core/css/css_style_declaration.h"
#include "core/layout/box_subject.h"
#include "core/layout/flex_item.h"
#include "core/layout/grid_explicit_tracks.h"
#include "core/layout/grid_placement.h"
#include <lexbor/core/base.h>   /* lexbor_realloc: the allocator the engine gives its refusal edge */
#include "solver/reclaim.h"

lxb_dom_element_t *grid_item_of(lxb_dom_element_t *container, BoxTreeChild c)
{
    char buf[160];

    /* css-grid-1 §6 "Grid Items" states css-flexbox-1 §4's rule word for word — "Each in-flow child of a grid
       container becomes a grid item, and each child text sequence is wrapped in an anonymous block container
       grid item", a white-space-only sequence not rendered — and §9 takes an absolutely positioned child out of
       the grid's layout, as §4.1 does a flex container's, so §4's classification answers for a grid. */
    if (box_tree_child_is_generated(c))
        DFAILF("%s has a pseudo-element child box, which css-grid-1 §6 \"Grid Items\" makes a grid item. "
               "BUILD the pseudo-element as an item of the track sizing",
               box_subject(container, buf, sizeof buf));
    switch (flex_item_child_kind(container, c.node)) {
    case FLEX_ITEM_CHILD_NONE:
        return NULL;
    case FLEX_ITEM_CHILD_TEXT:
        DFAILF("%s has a child text sequence, which css-grid-1 §6 wraps in an anonymous block container grid "
               "item. BUILD that item's contributions (core/layout/intrinsic_size.h's run sizes)",
               box_subject(container, buf, sizeof buf));
        return NULL;
    case FLEX_ITEM_CHILD_ELEMENT:
        break;
    }
    return lxb_dom_interface_element(c.node);
}

/* One `<grid-line>` (§8.3): `auto`, a line number, or a span, either of which may count only the lines of one
   name. A lone `<custom-ident>` is a line number of 1 with `ident` set, which §8.3 first matches against a
   named area's edge and §8.4's shorthands copy across. `name` is owned (`gp_line_free`). */
typedef enum { GP_AUTO = 0, GP_LINE, GP_SPAN } GpKind;
typedef struct {
    GpKind kind;
    long   n;
    char  *name;
    bool   ident;
} GpLine;

static const GpLine GP_LINE_AUTO = { GP_AUTO, 0, NULL, false };

static void gp_line_free(GpLine *l)
{
    free(l->name);
    *l = GP_LINE_AUTO;
}

static GpLine gp_line_copy(const GpLine *l)
{
    GpLine out = *l;

    if (l->name != NULL) {
        out.name = reclaim_strdup(l->name);
        CHECK(out.name != NULL, "css-grid-1 §8.4: out of memory copying a `<custom-ident>` across a shorthand");
    }
    return out;
}

static bool gp_token_is(const lxb_css_syntax_token_string_t *s, const char *lower)
{
    return s->length == strlen(lower) && strncasecmp((const char *)s->data, lower, s->length) == 0;
}

/* `v` (its first `len` bytes) as a `<grid-line>`, over CSS Syntax 3's tokens so an escaped `<custom-ident>`
   arrives unescaped: `auto | <custom-ident> | [ <integer> && <custom-ident>? ] | [ span && [ <integer> ||
   <custom-ident> ] ]`, where the `<custom-ident>` "additionally excludes the keywords span and auto". A value
   outside the grammar is an invalid declaration, which leaves the property at its initial `auto`. */
static GpLine gp_parse_line(const char *v, size_t len)
{
    GpLine out = GP_LINE_AUTO;
    lxb_css_syntax_tokenizer_t *tkz = lxb_css_syntax_tokenizer_create();
    lxb_css_syntax_token_t *t;
    bool ok = true, span = false, have_int = false, is_auto = false;
    long n = 0;
    int count = 0;
    char *name = NULL;

    CHECK(tkz != NULL && lxb_css_syntax_tokenizer_init(tkz) == LXB_STATUS_OK,
          "css-grid-1 §8.3: the placement tokenizer could not be created");
    lxb_css_syntax_tokenizer_buffer_set(tkz, (const lxb_char_t *)v, len);
    for (t = lxb_css_syntax_token(tkz); ok; t = lxb_css_syntax_token(tkz)) {
        CHECK(t != NULL, "css-grid-1 §8.3: the placement tokenizer failed to allocate a token");
        if (t->type == LXB_CSS_SYNTAX_TOKEN__EOF) break;
        if (t->type != LXB_CSS_SYNTAX_TOKEN_WHITESPACE) {
            count++;
            if (t->type == LXB_CSS_SYNTAX_TOKEN_IDENT) {
                const lxb_css_syntax_token_string_t *s = lxb_css_syntax_token_string(t);

                if (gp_token_is(s, "span")) {
                    ok = !span;
                    span = true;
                } else if (gp_token_is(s, "auto")) {
                    is_auto = true;
                } else if (name != NULL) {
                    ok = false;
                } else {
                    name = lexbor_malloc(s->length + 1);
                    CHECK(name != NULL, "css-grid-1 §8.3: out of memory copying a `<custom-ident>`");
                    memcpy(name, s->data, s->length);
                    name[s->length] = '\0';
                }
            } else if (t->type == LXB_CSS_SYNTAX_TOKEN_NUMBER && !lxb_css_syntax_token_number(t)->is_float &&
                       !have_int) {
                have_int = true;
                n = (long)lxb_css_syntax_token_number(t)->num;
            } else {
                ok = false;
            }
        }
        lxb_css_syntax_token_consume(tkz);
    }
    lxb_css_syntax_tokenizer_destroy(tkz);
    /* "An <integer> value of zero makes the declaration invalid", and a span takes `<integer [1,∞]>`. */
    if (is_auto && count > 1) ok = false;
    if (span && (have_int ? n < 1 : name == NULL)) ok = false;
    if (!span && have_int && n == 0) ok = false;
    if (!ok || count == 0 || is_auto) {
        free(name);
        return out;
    }
    out.kind = span ? GP_SPAN : GP_LINE;
    out.n = have_int ? n : 1;
    out.name = name;
    out.ident = !span && !have_int;
    return out;
}

/* The cascaded text of `name` on `el`, or NULL when it is undeclared or at its initial `auto`. */
static char *gp_declared(lxb_dom_element_t *el, const char *name)
{
    char *v = cssom_cascaded_value(el, name);

    if (v != NULL && (strcasecmp(v, "auto") == 0 || strcasecmp(v, "initial") == 0 || strcasecmp(v, "unset") == 0)) {
        free(v);
        return NULL;
    }
    return v;
}

/* The `i`th slash-separated part of `v`, parsed; false when there is none. */
static bool gp_part(const char *v, int i, GpLine *out)
{
    const char *p = v;

    for (; i > 0; i--) {
        p = strchr(p, '/');
        if (p == NULL) return false;
        p++;
    }
    *out = gp_parse_line(p, strchr(p, '/') ? (size_t)(strchr(p, '/') - p) : strlen(p));
    return true;
}

/* §8.4's rule for an omitted part: "if [the other] is a <custom-ident>", it is set to that `<custom-ident>`;
   otherwise to `auto`. */
static GpLine gp_part_or_copy(const char *v, int i, const GpLine *from)
{
    GpLine out;

    if (gp_part(v, i, &out)) return out;
    return from->ident ? gp_line_copy(from) : GP_LINE_AUTO;
}

/* The start and end `<grid-line>`s of one axis of `el`, from the longhands or §8.4's shorthands. The cascade
   does not expand these shorthands, so one declared beside its own longhand would need their cascade order
   to resolve and is refused by name. */
static void gp_axis_lines(lxb_dom_element_t *el, bool rows, GpLine *start, GpLine *end)
{
    const char *ls = rows ? "grid-row-start" : "grid-column-start";
    const char *le = rows ? "grid-row-end" : "grid-column-end";
    const char *sh = rows ? "grid-row" : "grid-column";
    char *vs = gp_declared(el, ls), *ve = gp_declared(el, le), *vsh = gp_declared(el, sh);
    char *varea = gp_declared(el, "grid-area");
    char buf[160];

    *start = *end = GP_LINE_AUTO;
    if ((vsh != NULL) + (varea != NULL) + (vs != NULL || ve != NULL) > 1)
        DFAILF("%s declares a css-grid-1 §8.4 placement shorthand beside a property it sets, which only the "
               "cascade order of the two declarations resolves. BUILD the shorthands' expansion in the cascade",
               box_subject(el, buf, sizeof buf));
    if (vs != NULL) *start = gp_parse_line(vs, strlen(vs));
    if (ve != NULL) *end = gp_parse_line(ve, strlen(ve));
    /* §8.4: `grid-row`/`grid-column` set start before the slash and end after it; `grid-area` sets row-start,
       column-start, row-end, column-end in that order, and an omitted column-start copies a row-start
       `<custom-ident>` ("all four longhands are set to that value"). */
    if (vsh != NULL) {
        (void)gp_part(vsh, 0, start);
        *end = gp_part_or_copy(vsh, 1, start);
    }
    if (varea != NULL) {
        GpLine row_start = GP_LINE_AUTO;

        (void)gp_part(varea, 0, &row_start);
        if (rows) {
            *start = row_start;
            *end = gp_part_or_copy(varea, 2, &row_start);
        } else {
            *start = gp_part_or_copy(varea, 1, &row_start);
            *end = gp_part_or_copy(varea, 3, start);
            gp_line_free(&row_start);
        }
    }
    free(vs);
    free(ve);
    free(vsh);
    free(varea);
}

/* One axis of the explicit grid (§7.1 "The Explicit Grid"): its track count, the template whose areas name its
   lines, and the track list whose `<line-names>` name them (NULL for a `none` list). */
typedef struct {
    const CssGridTemplateAreas *areas;
    const CssGridTrackList *lines;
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
    size_t i, n = strlen(name), have = 0, cap = (ax->lines ? ax->lines->nnames : 0) + ax->areas->n, w;
    long *at = lexbor_malloc((cap ? cap : 1) * sizeof *at);

    CHECK(at != NULL, "css-grid-1 §8.3: out of memory collecting a grid line's name");
    for (i = 0; ax->lines != NULL && i < ax->lines->nnames; i++)
        if (strcmp(ax->lines->names[i].name, name) == 0) at[have++] = (long)ax->lines->names[i].line;
    for (i = 0; i < ax->areas->n; i++) {
        const CssGridArea *a = &ax->areas->areas[i];
        size_t k = strlen(a->name);

        if (n == k + 6 && strncmp(name, a->name, k) == 0 && strcmp(name + k, "-start") == 0)
            at[have++] = (long)(ax->rows ? a->row_start : a->col_start);
        else if (n == k + 4 && strncmp(name, a->name, k) == 0 && strcmp(name + k, "-end") == 0)
            at[have++] = (long)(ax->rows ? a->row_end : a->col_end);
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
static long gp_line_at(const GpAxis *ax, const GpLine *l, bool end_side)
{
    long at, have, *lines;

    DCHECK(l->kind == GP_LINE, "a grid line index was asked of a placement that is not a line");
    if (l->name == NULL) return l->n > 0 ? l->n - 1 : (long)ax->explicit_tracks + 1 + l->n;
    if (l->ident) {
        size_t k = strlen(l->name);
        char *edge = lexbor_malloc(k + 7);

        CHECK(edge != NULL, "css-grid-1 §8.3: out of memory naming a grid area's edge");
        memcpy(edge, l->name, k);
        strcpy(edge + k, end_side ? "-end" : "-start");
        have = (long)gp_named_lines(ax, edge, &lines);
        free(edge);
        at = have > 0 ? lines[0] : 0;
        free(lines);
        if (have > 0) return at;
    }
    have = (long)gp_named_lines(ax, l->name, &lines);
    if (l->n > 0) at = have >= l->n ? lines[l->n - 1] : (long)ax->explicit_tracks + (l->n - have);
    else at = have >= -l->n ? lines[have + l->n] : -((-l->n) - have);
    free(lines);
    return at;
}

/* The line a span `l` reaches from line `from`, endward or startward: "N lines from its opposite edge in the
   corresponding direction", counting only lines of `l->name` when it has one, and assuming "all implicit grid
   lines on the side of the explicit grid corresponding to the search direction" have that name. */
static long gp_span_from(const GpAxis *ax, const GpLine *l, long from, bool endward)
{
    long at = 0, have = 0, *lines;
    size_t n, i;

    DCHECK(l->kind == GP_SPAN, "a grid span was asked of a placement that is not a span");
    if (l->name == NULL) return endward ? from + l->n : from - l->n;
    n = gp_named_lines(ax, l->name, &lines);
    for (i = 0; i < n && have < l->n; i++) {
        long x = endward ? lines[i] : lines[n - 1 - i];

        if (endward ? x > from : x < from) { at = x; have++; }
    }
    free(lines);
    if (have >= l->n) return at;
    if (endward) return (from > (long)ax->explicit_tracks ? from : (long)ax->explicit_tracks) + (l->n - have);
    return (from < 0 ? from : 0) - (l->n - have);
}

/* One axis's placement: its span, and whether its start track is definite. §8.3.1 "Grid Placement Conflict
   Handling" first: "If the start line is further end-ward than the end line, swap the two lines. If the start
   line is equal to the end line, remove the end line. If the placement contains two spans, remove the one
   contributed by the end grid-placement property. If the placement contains only a span for a named line,
   replace it with a span of 1." A missing span is 1 (§8.5: "if they're not explicitly specified, they default
   to 1"). */
static bool gp_axis_resolve(lxb_dom_element_t *el, const GpAxis *ax, size_t *track, size_t *span)
{
    GpLine s, e;
    long a = 0, b = 1;
    bool definite = true;
    char buf[160];

    gp_axis_lines(el, ax->rows, &s, &e);
    if (s.kind == GP_SPAN && e.kind == GP_SPAN) gp_line_free(&e);
    if (s.kind == GP_LINE && e.kind == GP_LINE) {
        a = gp_line_at(ax, &s, false);
        b = gp_line_at(ax, &e, true);
        if (a > b) { long t = a; a = b; b = t; }
        if (b == a) b = a + 1;
    } else if (s.kind == GP_LINE) {
        a = gp_line_at(ax, &s, false);
        b = e.kind == GP_SPAN ? gp_span_from(ax, &e, a, true) : a + 1;
    } else if (e.kind == GP_LINE) {
        b = gp_line_at(ax, &e, true);
        a = s.kind == GP_SPAN ? gp_span_from(ax, &s, b, false) : b - 1;
    } else {
        const GpLine *sp = s.kind == GP_SPAN ? &s : &e;

        definite = false;
        b = sp->kind == GP_SPAN && sp->name == NULL ? sp->n : 1;
    }
    gp_line_free(&s);
    gp_line_free(&e);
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
        unsigned char *grown = lexbor_calloc(o->majors ? o->majors * minors : 1, 1);

        CHECK(grown != NULL, "css-grid-1 §8.5: out of memory marking occupied grid cells");
        for (r = 0; r < o->majors; r++) memcpy(grown + r * minors, o->bits + r * o->minors, o->minors);
        free(o->bits);
        o->bits = grown;
        o->minors = minors;
    }
    if (major + ms > o->majors) {
        size_t majors = major + ms > 2 * o->majors ? major + ms : 2 * o->majors;
        unsigned char *grown = lexbor_realloc(o->bits, majors * o->minors);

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
    free(p->cells);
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
    return n > from_areas ? n : from_areas;
}

void grid_placement_run(lxb_dom_element_t *container, bool intrinsic, bool as_if_empty, GridPlacement *out)
{
    BoxTreeChild c;
    CssGridTemplateAreas areas;
    CssGridAutoFlow flow;
    GpAxis row_axis, col_axis;
    GridExplicitTracks row_tracks, col_tracks;
    size_t n = 0, cap = 0, i, explicit_columns, explicit_rows, minors, majors;
    size_t cursor_major = 0, cursor_minor = 0, *lock_cursor = NULL, lock_cursors = 0;
    lxb_dom_element_t **items = NULL;
    GpItem *it;
    GpOccupancy o = { NULL, 0, 0 };

    DCHECK(out != NULL, "a grid was placed with nowhere to put it");
    flow = css_computed_grid_auto_flow(container);
    (void)css_computed_grid_template_areas(container, &areas);
    explicit_columns = gp_explicit_tracks(container, &areas, false, intrinsic, &col_tracks);
    explicit_rows = gp_explicit_tracks(container, &areas, true, intrinsic, &row_tracks);
    row_axis.areas = col_axis.areas = &areas;
    row_axis.lines = &row_tracks.list;
    col_axis.lines = &col_tracks.list;
    row_axis.rows = true;
    col_axis.rows = false;
    row_axis.explicit_tracks = explicit_rows;
    col_axis.explicit_tracks = explicit_columns;
    for (c = box_tree_first_child(container); !as_if_empty && box_tree_child_exists(c);
         c = box_tree_next_sibling(container, c)) {
        lxb_dom_element_t *e = grid_item_of(container, c);

        if (e == NULL) continue;
        if (n == cap) {
            lxb_dom_element_t **grown = lexbor_realloc(items, (cap = cap ? 2 * cap : 8) * sizeof *grown);

            CHECK(grown != NULL, "css-grid-1 §8.5: out of memory listing grid items");
            items = grown;
        }
        items[n++] = e;
    }
    out->cells = lexbor_calloc(n ? n : 1, sizeof *out->cells);
    it = lexbor_calloc(n ? n : 1, sizeof *it);
    CHECK(out->cells && it, "css-grid-1 §8.5: out of memory placing grid items");
    for (i = 0; i < n; i++) {
        bool row_def, col_def;
        size_t row_at, col_at, rs, cs;

        row_def = gp_axis_resolve(items[i], &row_axis, &row_at, &rs);
        col_def = gp_axis_resolve(items[i], &col_axis, &col_at, &cs);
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
                size_t *grown = lexbor_realloc(lock_cursor, want * sizeof *grown);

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
        if (it[i].major + it[i].major_span > majors) majors = it[i].major + it[i].major_span;
        out->cells[i].row = flow.column ? it[i].minor : it[i].major;
        out->cells[i].col = flow.column ? it[i].major : it[i].minor;
        out->cells[i].rows = flow.column ? it[i].minor_span : it[i].major_span;
        out->cells[i].cols = flow.column ? it[i].major_span : it[i].minor_span;
    }
    out->n = n;
    out->columns = flow.column ? majors : minors;
    out->rows = flow.column ? minors : majors;
    free(items);
    free(it);
    free(lock_cursor);
    free(o.bits);
    grid_explicit_tracks_free(&row_tracks);
    grid_explicit_tracks_free(&col_tracks);
    css_grid_template_areas_free(&areas);
}
