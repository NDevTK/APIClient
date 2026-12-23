/* See core/layout/svg_text_layout.h. */
#include <math.h>
#include <stdlib.h>
#include <string.h>

#include <unicode/uchar.h>

#include "check.h"
#include "core/css/css_cascade_pass.h"
#include "core/css/css_computed_value.h"
#include "core/css/css_display.h"
#include "core/css/font_metrics.h"
#include "core/layout/svg_text_layout.h"
#include "core/layout/text_run.h"
#include "core/svg/svg_geometry.h"
#include "core/svg/svg_length.h"
#include "core/svg/svg_matrix.h"
#include "core/svg/svg_structure.h"
#include <lexbor/core/base.h>   /* lexbor_malloc: the allocator the engine gives its refusal edge */

typedef struct {
    double *v;   /* owned */
    size_t n;
} StList;

#define ST_NONE SVG_TEXT_NO_BOX

/* One element of the text. */
typedef struct {
    lxb_dom_element_t *el, *style;
    size_t parent;              /* ST_NONE for the `text` itself */
    size_t from;                /* the first addressable character in it, ST_NONE before one is met */
    StList x, y, dx, dy, turn;
    double raised;              /* how far its baseline is shifted up from the text's line, its ancestors' shifts in */
    double lowered;             /* its characters' places under that */
    double under;               /* their glyphs' baseline under their places */
    double above, below;        /* its font's ascent and descent */
    bool ltr;
    bool boxed;                 /* it has a character cell, in `bbox` (x0, y0, x1, y1) */
    double bbox[4];
} StBox;

typedef struct {
    uintptr_t style;
    size_t box;
} StKey;

typedef struct {
    StBox *box;
    size_t n, cap;
    StKey *by_style;            /* the boxes in the order of `style` */
    char **text;                /* what the measurement borrows, owned */
    size_t texts, texts_cap;
    double vw, vh, scale, zoom;
} StText;

/* One addressable character: its place, its advance, and what turns it. */
typedef struct {
    size_t item, box;
    double x, y, advance, turn;
    bool chunk;
} StChar;

/* ---- the attributes ------------------------------------------------------------------------------------------ */

/* The list of `name` on `el`, a <number> each on no `axis`. A value in error is an empty list, and an empty item ends a list
   of lengths, as in Blink's SVGLengthList and SVGNumberList. */
static StList st_list(lxb_dom_element_t *el, lxb_dom_element_t *style, const char *name, const SvgAxis *axis, double vw,
                      double vh)
{
    char *text = svg_attr(el, name), *p = text;
    StList l = { NULL, 0 };
    size_t cap = 0;

    if (text == NULL) return l;
    while (svg_wsp(*p)) p++;
    while (*p != '\0') {
        char *from = p, end;
        const char *q = p;
        double v;
        bool ok;

        while (*p != '\0' && *p != ',' && !svg_wsp(*p)) p++;
        if (p == from && axis != NULL) break;
        end = *p;
        *p = '\0';
        ok = axis != NULL ? svg_length(style, from, *axis, vw, vh, &v) : svg_number(&q, &v) && *q == '\0';
        *p = end;
        if (!ok) {
            l.n = 0;
            break;
        }
        if (l.n == cap) {
            cap = cap != 0 ? cap * 2 : 4;
            l.v = lexbor_realloc(l.v, cap * sizeof *l.v);
            CHECK(l.v != NULL, "out of memory reading the places of an SVG text's characters");
        }
        l.v[l.n++] = v;
        while (svg_wsp(*p)) p++;
        if (*p == ',') p++;
        while (svg_wsp(*p)) p++;
    }
    free(text);
    return l;
}

/* ---- the baselines ------------------------------------------------------------------------------------------- */

/* The ascent over the baseline `kind` names in a font of ascent `a` and descent `d` at `size`: Blink's
   FontMetrics::FloatAscentInternal, `auto` the alphabetic one. */
static double st_ascent_over(CssKeyword kind, FontId font, double a, double d, double size)
{
    switch (kind) {
    case CSS_KEYWORD_MIDDLE:
        return a - font_metrics_x_height_em(font) * size / 2;
    case CSS_KEYWORD_CENTRAL:
        return (a + d) / 2;
    case CSS_KEYWORD_HANGING:
        return a * 0.2;
    case CSS_KEYWORD_MATHEMATICAL:
        return a * 0.5;
    case CSS_KEYWORD_BEFORE_EDGE:
    case CSS_KEYWORD_TEXT_BEFORE_EDGE:
        return 0;
    case CSS_KEYWORD_AFTER_EDGE:
    case CSS_KEYWORD_TEXT_AFTER_EDGE:
    case CSS_KEYWORD_IDEOGRAPHIC:
        return a + d;
    default:
        return a;
    }
}

/* What Blink's InlineLayoutStateStack::ApplyBaselineShift does to a box of SVG text: SVG 2 §11.10.2.7's shift, a percentage of
   the font size and half the font's height for the two keywords, on its parent's, and §11.10.2.6's baseline of it alone. */
static void st_baselines(const StText *t, StBox *b)
{
    const FontId font = css_first_available_font(b->style);
    const double size = css_font_size_px(b->style).px / t->zoom;
    const CssKeyword dominant = css_computed_keyword(b->style, "dominant-baseline");
    const CssKeyword align = css_computed_keyword(b->style, "alignment-baseline");
    const CssLength shift = css_computed_length(b->style, "baseline-shift");
    const double own = t->scale > 0 ? t->scale : 1;
    double up = 0, over;

    b->above = size > 0 ? floor(font_metrics_ascent_em(font) * size * own + 0.5) / own : 0;
    b->below = size > 0 ? floor(font_metrics_descent_em(font) * size * own + 0.5) / own : 0;
    if (shift.kind == CSS_LENGTH_ABSOLUTE) up = shift.px.px / t->zoom;
    else if (shift.kind != CSS_LENGTH_KEYWORD) up = css_length_resolve_pct(shift, css_px(size)).px;
    else if (shift.keyword == CSS_KEYWORD_SUB) up = -(b->above + b->below) / 2;
    else if (shift.keyword == CSS_KEYWORD_SUPER) up = (b->above + b->below) / 2;
    if (b->parent != ST_NONE) up += t->box[b->parent].raised;
    b->raised = up;
    over = st_ascent_over(dominant, font, b->above, b->below, size);
    b->under = b->above - over;
    if (align != CSS_KEYWORD_AUTO && align != CSS_KEYWORD_BASELINE)
        b->lowered = over - st_ascent_over(align, font, b->above, b->below, size);
}

/* ---- the text ------------------------------------------------------------------------------------------------ */

static size_t st_box(StText *t, lxb_dom_element_t *el, lxb_dom_element_t *style, size_t parent, bool places)
{
    static const SvgAxis X = SVG_AXIS_X, Y = SVG_AXIS_Y;
    StBox *b;

    if (t->n == t->cap) {
        t->cap = t->cap != 0 ? t->cap * 2 : 4;
        t->box = lexbor_realloc(t->box, t->cap * sizeof *t->box);
        CHECK(t->box != NULL, "out of memory listing the elements of an SVG text");
    }
    b = &t->box[t->n];
    memset(b, 0, sizeof *b);
    b->el = el;
    b->style = style;
    b->parent = parent;
    b->from = ST_NONE;
    b->ltr = !css_computed_keyword_is(style, "direction", CSS_KEYWORD_RTL);
    if (places) {
        b->x = st_list(el, style, "x", &X, t->vw, t->vh);
        b->y = st_list(el, style, "y", &Y, t->vw, t->vh);
        b->dx = st_list(el, style, "dx", &X, t->vw, t->vh);
        b->dy = st_list(el, style, "dy", &Y, t->vw, t->vh);
        b->turn = st_list(el, style, "rotate", NULL, t->vw, t->vh);
    }
    st_baselines(t, b);
    return t->n++;
}

/* A character the text's one line cannot be kept on, U+0085, U+2028 or U+2029: its bytes at `p`, or 0. */
static size_t st_break_bytes(const lxb_char_t *p, size_t left)
{
    if (left >= 2 && p[0] == 0xC2 && p[1] == 0x85) return 2;
    if (left >= 3 && p[0] == 0xE2 && p[1] == 0x80 && (p[2] == 0xA8 || p[2] == 0xA9)) return 3;
    return 0;
}

/* Text node `n` in `style`, its tabs and segment breaks the spaces Blink's LayoutSVGInlineText makes of them. */
static void st_collect(StText *t, TextRunMeasure *m, const lxb_dom_node_t *n, lxb_dom_element_t *style)
{
    const lexbor_str_t *data = &((const lxb_dom_character_data_t *)n)->data;
    const size_t len = data->data != NULL ? data->length : 0;
    TextRunText run;
    char *copy;
    size_t to = 0;

    if (len == 0) return;
    copy = lexbor_malloc(len);
    CHECK(copy != NULL, "out of memory copying an SVG text");
    if (t->texts == t->texts_cap) {
        t->texts_cap = t->texts_cap != 0 ? t->texts_cap * 2 : 4;
        t->text = lexbor_realloc(t->text, t->texts_cap * sizeof *t->text);
        CHECK(t->text != NULL, "out of memory listing an SVG text's characters");
    }
    t->text[t->texts++] = copy;
    for (size_t i = 0; i < len;) {
        const size_t wide = st_break_bytes(data->data + i, len - i);
        const lxb_char_t c = data->data[i];

        copy[to++] = wide != 0 || (c >= 0x09 && c <= 0x0D) ? ' ' : (char)c;
        i += wide != 0 ? wide : 1;
    }
    text_run_measure_chars_begin(m, style, (const lxb_char_t *)copy, to, &run);
    while (!text_run_measure_text_done(&run)) text_run_measure_text_step(m, &run);
}

/* The elements of a `text` and their characters, in tree order. */
static void st_walk(StText *t, TextRunMeasure *m, lxb_dom_element_t *text, lxb_dom_element_t *style)
{
    lxb_dom_node_t *const root = lxb_dom_interface_node(text), *n = root->first_child;
    size_t in = st_box(t, text, style, ST_NONE, true);

    while (n != NULL) {
        bool enter = false;

        if (n->type == LXB_DOM_NODE_TYPE_TEXT || n->type == LXB_DOM_NODE_TYPE_CDATA_SECTION) {
            st_collect(t, m, n, t->box[in].style);
        } else if (n->type == LXB_DOM_NODE_TYPE_ELEMENT && n->ns == LXB_NS_SVG) {
            lxb_dom_element_t *el = lxb_dom_interface_element(n);
            const bool tspan = svg_geometry_name_is(el, "tspan");

            if (svg_geometry_name_is(el, "textPath"))
                DFAIL("SVG 2 §11.8's `textPath` is not laid out. BUILD §11.8.3 \"Text on a path layout rules\" over "
                      "core/graphics/raster_path.h's lengths");
            if (tspan || svg_geometry_name_is(el, "a")) {
                lxb_dom_element_t *s = t->box[in].style == t->box[in].el ? el : css_cascade_pass_instance(el, t->box[in].style);
                const CssDisplay d = css_computed_display(s);

                if (d.kind != CSS_DISPLAY_BOX || d.keyword != CSS_KEYWORD_NONE) {
                    in = st_box(t, el, s, in, tspan);
                    enter = true;
                }
            }
        }
        if (enter && n->first_child != NULL) {
            n = n->first_child;
            continue;
        }
        if (enter) in = t->box[in].parent;
        while (n->next == NULL && n->parent != root) {
            n = n->parent;
            in = t->box[in].parent;
        }
        n = n->next;
    }
    DCHECK(in == 0, "the walk of an SVG text ended inside one of its elements");
}

static int st_key_order(const void *a, const void *b)
{
    const uintptr_t x = ((const StKey *)a)->style, y = ((const StKey *)b)->style;

    return x < y ? -1 : x > y;
}

static void st_index(StText *t)
{
    t->by_style = lexbor_malloc(t->n * sizeof *t->by_style);
    CHECK(t->by_style != NULL, "out of memory ordering the elements of an SVG text");
    for (size_t i = 0; i < t->n; i++) t->by_style[i] = (StKey){ (uintptr_t)t->box[i].style, i };
    qsort(t->by_style, t->n, sizeof *t->by_style, st_key_order);
}

/* The box whose computed values are `style`'s. */
static size_t st_box_of(const StText *t, const lxb_dom_element_t *style)
{
    const StKey key = { (uintptr_t)style, 0 };
    const StKey *k = bsearch(&key, t->by_style, t->n, sizeof *t->by_style, st_key_order);

    CHECK(k != NULL, "a character of an SVG text is in none of its elements");
    return k->box;
}

/* ---- the places ---------------------------------------------------------------------------------------------- */

/* The value `list` (a member of StBox) of character `at` has for the character in box `b`: of the nearest element around it
   with one left. False where none has. */
static bool st_value(const StText *t, size_t b, size_t list, size_t at, double *out)
{
    for (; b != ST_NONE; b = t->box[b].parent) {
        const StList *l = (const StList *)((const char *)&t->box[b] + list);
        const size_t k = at - t->box[b].from;

        if (k >= l->n) continue;
        *out = l->v[k];
        return true;
    }
    return false;
}

/* What turns it: the nearest `rotate`, whose last value goes on. */
static double st_turn(const StText *t, size_t b, size_t at)
{
    for (; b != ST_NONE; b = t->box[b].parent) {
        const StList *l = &t->box[b].turn;

        if (l->n != 0) return l->v[at - t->box[b].from < l->n ? at - t->box[b].from : l->n - 1];
    }
    return 0;
}

/* The algorithm's steps 3, 4 and 6: every character where the lists put it. */
static void st_place(StText *t, const TextRunMeasure *m, const TextRunVisualLine *line, StChar *c, size_t n)
{
    double sx = 0, sy = 0, dx = 0, dy = 0, owed_x = 0, owed_y = 0;
    const lxb_dom_element_t *style = NULL;
    size_t box = 0;

    for (size_t i = 0; i < n; i++) {
        const double left = text_run_visual_line_left(line, c[i].item).px / t->zoom;
        double x = 0, y = 0, d;
        bool has_x = false, has_y = false;

        if (text_run_measure_item_style(m, c[i].item) != style) {
            style = text_run_measure_item_style(m, c[i].item);
            box = st_box_of(t, style);
        }
        c[i].box = box;
        c[i].advance = text_run_visual_line_right(line, c[i].item).px / t->zoom - left;
        for (size_t b = box; b != ST_NONE && t->box[b].from == ST_NONE; b = t->box[b].parent) t->box[b].from = i;
        if (st_value(t, box, offsetof(StBox, dx), i, &d)) owed_x += d;
        if (st_value(t, box, offsetof(StBox, dy), i, &d)) owed_y += d;
        if (i == 0 || !u_hasBinaryProperty((UChar32)text_run_measure_item_cp(m, c[i].item), UCHAR_GRAPHEME_EXTEND)) {
            has_x = st_value(t, box, offsetof(StBox, x), i, &x);
            has_y = st_value(t, box, offsetof(StBox, y), i, &y);
            c[i].chunk = i == 0 || has_x || has_y;
            if (has_x || i == 0) {
                sx = x - left;
                dx = 0;
            }
            if (has_y) {
                sy = y;
                dy = 0;
            }
            dx += owed_x;
            dy += owed_y;
            owed_x = owed_y = 0;
        }
        c[i].turn = st_turn(t, box, i);
        c[i].x = left + sx + dx;
        c[i].y = sy + dy - t->box[box].raised + t->box[box].lowered;
    }
}

/* Step 7: each chunk moved by the `text-anchor` of its first character. */
static void st_anchor(const StText *t, StChar *c, size_t n)
{
    for (size_t i = 0, j; i < n; i = j) {
        const StBox *b = &t->box[c[i].box];
        const CssKeyword anchor = css_computed_keyword(b->style, "text-anchor");
        double lo = INFINITY, hi = -INFINITY, move;

        for (j = i; j < n && (j == i || !c[j].chunk); j++) {
            lo = fmin(lo, c[j].x);
            hi = fmax(hi, c[j].x + c[j].advance);
        }
        if (anchor == CSS_KEYWORD_MIDDLE) move = c[i].x - (lo + hi) / 2;
        else move = c[i].x - ((anchor == CSS_KEYWORD_START) == b->ltr ? lo : hi);
        for (size_t k = i; k < j; k++) c[k].x += move;
    }
}

/* ---- the glyphs ---------------------------------------------------------------------------------------------- */

static void st_cell(StText *t, const StChar *c)
{
    StBox *b = &t->box[c->box];
    const double top = b->under - b->above, bottom = b->under + b->below, a = c->turn * (M_PI / 180);
    const SvgMatrix m = { cos(a), sin(a), -sin(a), cos(a), c->x, c->y };
    double cell[4];

    svg_matrix_map_box(m, (const double[4]){ 0, top, c->advance, bottom }, cell);
    svg_box_unite(b->bbox, &b->boxed, cell);
}

/* An element's box holds those of the ones in it, which come after it. */
static void st_boxes(StText *t)
{
    for (size_t i = t->n; i-- > 1;)
        if (t->box[i].boxed) svg_box_unite(t->box[t->box[i].parent].bbox, &t->box[t->box[i].parent].boxed, t->box[i].bbox);
}

static void st_glyphs(StText *t, const TextRunMeasure *m, const TextRunVisualLine *line, const StChar *c, size_t n,
                      SvgTextLayout *out)
{
    size_t cap = 0;

    for (size_t i = 0; i < n; i++) {
        const StBox *b = &t->box[c[i].box];
        const HarfBuzzGlyph *g;
        const size_t ng = text_run_measure_item_glyphs(m, c[i].item, &g);
        const bool rtl = text_run_visual_line_rtl(line, c[i].item);
        double pen = 0;

        st_cell(t, &c[i]);
        if (out->n + ng > cap) {
            cap = (out->n + ng) * 2;
            out->v = lexbor_realloc(out->v, cap * sizeof *out->v);
            CHECK(out->v != NULL, "out of memory listing the glyphs of an SVG text");
        }
        for (size_t k = 0; k < ng; k++) {
            const HarfBuzzGlyph *h = &g[rtl ? ng - 1 - k : k];

            out->v[out->n++] = (SvgTextGlyph){ .glyph = h->glyph,
                                               .face = text_run_measure_item_face(m, c[i].item),
                                               .synthesis = text_run_measure_item_synthesis(m, c[i].item),
                                               .em = text_run_measure_item_font_size(m, c[i].item).px / t->zoom,
                                               .x = c[i].x + (pen + h->x_offset) / 65536.0 / t->zoom,
                                               .y = c[i].y + b->under - h->y_offset / 65536.0 / t->zoom,
                                               .turn = c[i].turn, .at_x = c[i].x, .at_y = c[i].y,
                                               .box = c[i].box };
            pen += h->x_advance;
        }
    }
}

static void st_free(StText *t)
{
    for (size_t i = 0; i < t->n; i++) {
        free(t->box[i].x.v);
        free(t->box[i].y.v);
        free(t->box[i].dx.v);
        free(t->box[i].dy.v);
        free(t->box[i].turn.v);
    }
    for (size_t i = 0; i < t->texts; i++) free(t->text[i]);
    free(t->box);
    free(t->by_style);
    free(t->text);
}

void svg_text_layout(lxb_dom_element_t *text, lxb_dom_element_t *style, double vw, double vh, double scale,
                     SvgTextLayout *out)
{
    StText t = { .vw = vw, .vh = vh, .scale = scale, .zoom = css_effective_zoom(style) };
    TextRunMeasure m;

    DCHECK(text != NULL && style != NULL && out != NULL && svg_geometry_name_is(text, "text"),
           "an SVG text was laid out of an element that is no `text`");
    memset(out, 0, sizeof *out);
    text_run_measure_init(&m);
    st_walk(&t, &m, text, style);
    text_run_measure_finish_begin(&m);
    while (!text_run_measure_finish_done(&m)) text_run_measure_finish_step(&m);
    if (m.count > 0) {
        TextRunLine line = { .from = 0, .to = m.count };
        TextRunVisualLine visual;
        TextRunLineSum sum;
        StChar *c = lexbor_calloc(m.count, sizeof *c);
        size_t n = 0;

        CHECK(c != NULL, "out of memory placing the characters of an SVG text");
        text_run_line_begin(&sum, &m, &line);
        while (!text_run_line_step(&sum, &m, &line)) { }
        text_run_visual_line_begin(&visual, &m, line);
        for (size_t i = 0; i < m.count; i++)
            if (text_run_measure_item_is_text(&m, i)) c[n++].item = i;
        st_index(&t);
        st_place(&t, &m, &visual, c, n);
        st_anchor(&t, c, n);
        st_glyphs(&t, &m, &visual, c, n, out);
        text_run_visual_line_release(&visual);
        free(c);
    }
    text_run_measure_release(&m);
    out->box = lexbor_malloc(t.n * sizeof *out->box);
    CHECK(out->box != NULL, "out of memory listing the elements of an SVG text");
    st_boxes(&t);
    out->boxes = t.n;
    for (size_t i = 0; i < t.n; i++) {
        out->box[i] = (SvgTextBox){ .el = t.box[i].el, .style = t.box[i].style, .parent = t.box[i].parent, .boxed = t.box[i].boxed };
        memcpy(out->box[i].bbox, t.box[i].bbox, sizeof out->box[i].bbox);
    }
    st_free(&t);
}

void svg_text_layout_free(SvgTextLayout *t)
{
    free(t->box);
    free(t->v);
    memset(t, 0, sizeof *t);
}

lxb_dom_element_t *svg_text_layout_text_of(lxb_dom_element_t *el)
{
    for (lxb_dom_node_t *n = lxb_dom_interface_node(el); svg_structure_is_element(n); n = n->parent) {
        el = lxb_dom_interface_element(n);
        if (svg_geometry_name_is(el, "text")) return el;
        if (!svg_geometry_name_is(el, "tspan") && !svg_geometry_name_is(el, "a") && !svg_geometry_name_is(el, "textPath")) return NULL;
    }
    return NULL;
}
