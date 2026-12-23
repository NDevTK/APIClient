/* SVG 2's rendering model for an outermost `svg`. See svg_paint.h. */
#include <ctype.h>
#include <math.h>
#include <stdbool.h>
#include <stdlib.h>
#include <string.h>
#include <strings.h>

#include <lexbor/dom/interfaces/attr.h>
#include <lexbor/dom/interfaces/element.h>
#include <lexbor/dom/interfaces/node.h>

#include "check.h"
#include "core/css/css_cascade_pass.h"
#include "core/css/css_color_scheme.h"
#include "core/css/css_color.h"
#include "core/css/css_paint.h"
#include "core/css/css_computed_value.h"
#include "core/css/css_display.h"
#include "core/css/css_length.h"
#include "core/css/css_transform.h"
#include "core/css/css_transform_matrix.h"
#include "core/css/font_metrics.h"
#include "core/dom/document.h"
#include "core/dom/element.h"
#include "core/frame/viewport.h"
#include "core/graphics/raster_path.h"
#include "core/graphics/raster_stroke.h"
#include "core/graphics/rasterizer.h"
#include "core/layout/svg_text_layout.h"
#include "core/paint/display_list.h"
#include "core/paint/svg_paint.h"
#include "core/paint/svg_paint_server.h"
#include "core/svg/svg_geometry.h"
#include "core/svg/svg_length.h"
#include "core/svg/svg_uri_reference.h"
#include <lexbor/core/base.h>   /* lexbor_malloc: the allocator the engine gives its refusal edge */

/* An affine map, x' = a·x + c·y + e, y' = b·x + d·y + f. */
typedef struct {
    double a, b, c, d, e, f;
} SvgMatrix;

static SvgMatrix sm_mul(SvgMatrix o, SvgMatrix i)
{
    SvgMatrix r = { o.a * i.a + o.c * i.b, o.b * i.a + o.d * i.b, o.a * i.c + o.c * i.d, o.b * i.c + o.d * i.d,
                    o.a * i.e + o.c * i.f + o.e, o.b * i.e + o.d * i.f + o.f };
    return r;
}

static SvgMatrix sm_translate_scale(double tx, double ty, double sx, double sy)
{
    SvgMatrix r = { sx, 0, 0, sy, tx, ty };
    return r;
}

/* One element of the walk: the map from its parent's user space to client CSS pixels, the nearest viewport's
   size in user units (SVG 2 §8.9 "Units"' percentage basis) and the clip rectangle in client CSS pixels. */
typedef struct {
    lxb_dom_element_t *el;
    lxb_dom_element_t *style;   /* whose computed values it is painted with: `el`, or its instance under a use element */
    SvgMatrix m;
    double vw, vh;
    double clip[4];          /* x0, y0, x1, y1 */
    bool exit;               /* the frame closes `el`'s opacity group */
    size_t chain;            /* the innermost use reference `el` is rendered under, or SVG_NO_CHAIN */
} SvgFrame;

#define SVG_NO_CHAIN ((size_t)-1)

/* One use reference being rendered: its referenced element and the reference it is itself rendered under. */
typedef struct {
    lxb_dom_element_t *target;
    size_t parent;
} SvgChain;

typedef struct {
    DisplayList *out;
    size_t marks;
    SvgFrame *v;
    size_t n, cap;
    SvgChain *chain;
    size_t chain_n, chain_cap;
} SvgWalk;

/* Whether rendering `target` under `chain` would render it inside itself: SVG 2 §5.5's circular reference. */
static bool svg_chain_has(const SvgWalk *w, size_t chain, lxb_dom_element_t *target)
{
    for (; chain != SVG_NO_CHAIN; chain = w->chain[chain].parent)
        if (w->chain[chain].target == target) return true;
    return false;
}

static size_t svg_chain_push(SvgWalk *w, size_t parent, lxb_dom_element_t *target)
{
    if (w->chain_n == w->chain_cap) {
        size_t cap = w->chain_cap ? w->chain_cap * 2 : 8;
        SvgChain *v = lexbor_realloc(w->chain, cap * sizeof *v);

        CHECK(v != NULL, "paint: OOM growing the SVG use references");
        w->chain = v;
        w->chain_cap = cap;
    }
    w->chain[w->chain_n].target = target;
    w->chain[w->chain_n].parent = parent;
    return w->chain_n++;
}

static void sw_push(SvgWalk *w, const SvgFrame *f)
{
    if (w->n == w->cap) {
        size_t cap = w->cap ? w->cap * 2 : 16;
        SvgFrame *v = lexbor_realloc(w->v, cap * sizeof *v);

        CHECK(v != NULL, "paint: OOM growing the SVG walk");
        w->v = v;
        w->cap = cap;
    }
    w->v[w->n++] = *f;
}

static bool svg_is_svg_element(lxb_dom_node_t *n)
{
    return n != NULL && n->type == LXB_DOM_NODE_TYPE_ELEMENT && n->ns == LXB_NS_SVG;
}

/* ---- paint ----------------------------------------------------------------------------------------------- */

/* SVG 2 §13.2 "Specifying paint": the paint of `f`'s `prop` (fill or stroke) at its `opacity_prop`, for a shape
   whose tight bounding box is `bbox` (NULL for none) under frame `f`: a colour in sRGB with the opacity in its
   alpha (`server` left empty), or a §14 gradient in `server`, which the caller frees. False for `none`, for a
   paint that lays no ink, and for `context-fill` and `context-stroke` outside a marker or a use element's shadow
   tree, which reference no paint. A <url> whose paint server reference is invalid paints its fallback, "If a paint
   server reference in a <paint> is invalid, and no fall-back value is given, no paint is rendered". */
static bool svg_paint(const SvgFrame *f, const char *prop, const char *opacity_prop, const double *bbox, CssColor *out,
                      SvgGradient *server)
{
    lxb_dom_element_t *el = f->style;
    char *v = css_computed_value(el, prop), *o;
    CssColor current;
    CssPaint paint;
    double opacity;
    bool ok;

    memset(server, 0, sizeof *server);
    DCHECKF(v != NULL, "the computed `%s` came back as no value; its registry row has an initial value", prop);
    ok = css_paint_split(v, &paint);
    DCHECKF(ok, "the computed `%s: %s` is outside SVG 2 §13.2's <paint> as lexbor's row serializes it", prop, v);
    o = css_computed_value(el, opacity_prop);
    DCHECKF(o != NULL, "the computed `%s` came back as no value", opacity_prop);
    opacity = fmin(1.0, fmax(0.0, strtod(o, NULL)));
    free(o);
    if (ok && paint.kind == CSS_PAINT_URL) {
        switch (svg_paint_server_resolve(f->el, paint.url, paint.url_len, bbox, f->vw, f->vh, opacity, out, server)) {
        case SVG_PAINT_SERVER_INVALID:
            break;
        case SVG_PAINT_SERVER_NONE:
            free(v);
            return false;
        case SVG_PAINT_SERVER_COLOR:
            free(v);
            return out->a > 0;
        case SVG_PAINT_SERVER_GRADIENT:
            /* The mark's colour is unread under a gradient; it is still an sRGB colour, as every mark's is. */
            memset(out, 0, sizeof *out);
            out->space = CSS_COLOR_SPACE_SRGB;
            free(v);
            return true;
        }
    }
    if (!ok || paint.color_len == 0) {
        free(v);
        return false;
    }
    ok = css_used_color(el, "color", &current);
    DCHECK(ok, "the used `color` of an SVG element came back as none; CSSOM §9 derives one for every element");
    ok = css_color_parse_in(paint.color, paint.color_len, &current, css_element_color_scheme(el), out);
    DCHECKF(ok, "the computed `%s: %s` holds no <color>; lexbor's row typed it as one", prop, v);
    free(v);
    if (!ok) return false;
    css_color_convert(out, CSS_COLOR_SPACE_SRGB);
    out->a = fmin(1.0, fmax(0.0, out->a)) * opacity;
    return out->a > 0;
}

static bool svg_kw(lxb_dom_element_t *el, const char *prop, const char *kw)
{
    char *v = css_computed_value(el, prop);
    bool is = v != NULL && strcmp(v, kw) == 0;

    free(v);
    return is;
}

/* One path mark painted with `color`, or with `path`'s gradient where it holds one (its colour then unread). */
static void svg_mark(SvgWalk *w, const SvgFrame *f, DisplayPath *path, const CssColor *color)
{
    DisplayMark m;

    memset(&m, 0, sizeof m);
    m.kind = DISPLAY_MARK_PATH;
    m.rect[0] = display_px(css_px(f->clip[0]));
    m.rect[1] = display_px(css_px(f->clip[1]));
    m.rect[2] = display_px(css_px(f->clip[2] > f->clip[0] ? f->clip[2] - f->clip[0] : 0));
    m.rect[3] = display_px(css_px(f->clip[3] > f->clip[1] ? f->clip[3] - f->clip[1] : 0));
    m.color = *color;
    m.path = display_list_add_path(w->out, path);
    display_list_append(w->out, &m);
    w->marks++;
}

/* SVG 2 §13.5.6 "Dashing strokes": the computed stroke-dasharray's lengths in user units after the path's ops in
   a buffer of its own (`dp->v` is replaced, and the caller frees it), and stroke-dashoffset. A list that sums to
   zero, or holds a length in error, strokes solid, as §13.5.6's dash positions answer for a zero sum. */
static void svg_dashes(lxb_dom_element_t *el, const SvgFrame *f, DisplayPath *dp)
{
    char *list = css_computed_value(el, "stroke-dasharray"), *off = css_computed_value(el, "stroke-dashoffset");
    char *tok, *next;
    double *v, offset = 0, sum = 0;
    size_t n = 0, cap = 4;

    DCHECK(list != NULL && off != NULL, "the computed stroke dashes came back as no value");
    if (strcmp(list, "none") == 0) {
        free(list);
        free(off);
        return;
    }
    v = lexbor_malloc((dp->ops + cap) * sizeof *v);
    CHECK(v != NULL, "paint: OOM copying a dashed path");
    memcpy(v, dp->v, dp->ops * sizeof *v);
    /* The computed list's items are joined by `, ` (core/css/css_computed_value.c), and an item may be a math
       function holding spaces and commas of its own, so the split is at a comma outside parentheses. */
    for (tok = list; tok != NULL && *tok != '\0'; tok = next) {
        size_t depth = 0, k;
        double d;

        for (k = 0; tok[k] != '\0' && (tok[k] != ',' || depth > 0); k++) {
            if (tok[k] == '(') depth++;
            else if (tok[k] == ')' && depth > 0) depth--;
        }
        next = tok[k] == ',' ? tok + k + 1 : NULL;
        tok[k] = '\0';
        while (svg_wsp(*tok)) tok++;
        if (!svg_length(el, tok, SVG_AXIS_OTHER, f->vw, f->vh, &d) || (d < 0 && strchr(tok, '(') == NULL)) {
            DFAILF("the computed stroke-dasharray item `%s` is not a non-negative length", tok);
            n = 0;
            break;
        }
        /* css-values-4 §10.12 "Range Checking": a math function's result is clamped to the item's range. */
        if (d < 0) d = 0;
        if (n == cap) {
            double *g = lexbor_realloc(v, (dp->ops + (cap *= 2)) * sizeof *v);

            CHECK(g != NULL, "paint: OOM growing a dash list");
            v = g;
        }
        v[dp->ops + n++] = d;
        sum += d;
    }
    if (!svg_length(el, off, SVG_AXIS_OTHER, f->vw, f->vh, &offset))
        DFAILF("the computed stroke-dashoffset `%s` is not a length", off);
    free(list);
    free(off);
    if (n == 0 || !(sum > 0)) {
        free(v);
        return;
    }
    dp->v = v;
    dp->dash_n = (uint32_t)n;
    dp->dash_offset = offset;
}

/* `p` painted as `f`'s element is, in §13.8 "Controlling paint operation order"'s normal order, fill then stroke. `bbox` is
   SVG 2 §8.10 "Bounding boxes"' object bounding box, which §8.11's units read, NULL for none; `rule` its fill rule. */
static void svg_ink(SvgWalk *w, const SvgFrame *f, SvgMatrix m, const RasterPath *p, const double *bbox, RasterFillRule rule)
{
    lxb_dom_element_t *el = f->style;
    DisplayPath dp;
    CssColor color;
    SvgGradient server;

    memset(&dp, 0, sizeof dp);
    dp.v = p->v;
    dp.ops = (uint32_t)p->n;
    dp.m[0] = m.a; dp.m[1] = m.b; dp.m[2] = m.c; dp.m[3] = m.d; dp.m[4] = m.e; dp.m[5] = m.f;
    if (svg_paint(f, "fill", "fill-opacity", bbox, &color, &server)) {
        dp.stroke = 0;
        dp.fill_rule = rule;
        dp.server = server;
        svg_mark(w, f, &dp, &color);
        svg_gradient_free(&server);
        memset(&dp.server, 0, sizeof dp.server);
    }
    if (svg_paint(f, "stroke", "stroke-opacity", bbox, &color, &server)) {
        char *sw = css_computed_value(el, "stroke-width"), *ml = css_computed_value(el, "stroke-miterlimit");
        double width = 0, limit = strtod(ml, NULL);

        if (!svg_length(el, sw, SVG_AXIS_OTHER, f->vw, f->vh, &width))
            DFAILF("the computed `stroke-width: %s` is not a length or percentage", sw);
        free(sw);
        free(ml);
        if (width > 0) {
            dp.stroke = 1;
            dp.width = width;
            dp.cap = svg_kw(el, "stroke-linecap", "round") ? RASTER_LINE_CAP_ROUND
                   : svg_kw(el, "stroke-linecap", "square") ? RASTER_LINE_CAP_SQUARE : RASTER_LINE_CAP_BUTT;
            /* §13.5.5: the miter join applies while 1 / sin(θ/2) <= stroke-miterlimit, never under a limit below
               1, where every miter is a bevel */
            dp.join = svg_kw(el, "stroke-linejoin", "round") ? RASTER_LINE_JOIN_ROUND
                    : svg_kw(el, "stroke-linejoin", "bevel") || limit < 1 ? RASTER_LINE_JOIN_BEVEL
                    : RASTER_LINE_JOIN_MITER;
            dp.miter_limit = limit < 1 ? 1 : limit;
            svg_dashes(el, f, &dp);
            dp.server = server;
            svg_mark(w, f, &dp, &color);
            if (dp.v != p->v) free(dp.v);
        }
        svg_gradient_free(&server);
    }
}

static void svg_shape(SvgWalk *w, const SvgFrame *f, SvgMatrix m)
{
    RasterPath p;
    double bbox[4];

    if (!css_computed_keyword_is(f->style, "visibility", CSS_KEYWORD_VISIBLE)) return;
    raster_path_init(&p);
    if (svg_geometry_equivalent_path(f->el, f->vw, f->vh, &p))
        svg_ink(w, f, m, &p, raster_path_tight_bounds(&p, bbox) ? bbox : NULL,
                svg_kw(f->style, "fill-rule", "evenodd") ? RASTER_FILL_EVENODD : RASTER_FILL_NONZERO);
    raster_path_free(&p);
}

static void svg_path_empty(RasterPath *p) { *p = (RasterPath){ .v = p->v, .cap = p->cap }; }

/* Opens a group of `opacity`, below 1, and with 1 closes the innermost. */
static void svg_group(SvgWalk *w, double opacity)
{
    DisplayMark g;

    memset(&g, 0, sizeof g);
    g.kind = opacity < 1 ? DISPLAY_MARK_GROUP_BEGIN : DISPLAY_MARK_GROUP_END;
    if (opacity < 1) g.opacity = opacity;
    display_list_append(w->out, &g);
    w->marks++;
}

/* Closes the opacity groups of the elements of `t` that are around box `from` and not around box `to`, and opens those that are
   around `to` alone. A child's box comes after its parent's. The `text`'s own group is svg_enter's. */
static void svg_text_groups(SvgWalk *w, const SvgTextLayout *t, size_t from, size_t to)
{
    size_t *open = NULL, n = 0, cap = 0;

    while (from != to) {
        if (from > to) {
            if (css_computed_opacity(t->box[from].style) < 1) svg_group(w, 1);
            from = t->box[from].parent;
            continue;
        }
        if (n == cap) {
            cap = cap ? cap * 2 : 8;
            open = lexbor_realloc(open, cap * sizeof *open);
            CHECK(open != NULL, "paint: OOM opening an SVG text's groups");
        }
        open[n++] = to;
        to = t->box[to].parent;
    }
    while (n > 0) {
        const double opacity = css_computed_opacity(t->box[open[--n]].style);

        if (opacity < 1) svg_group(w, opacity);
    }
    free(open);
}

/* Where a glyph whose origin `m` puts at `x`, `y` device pixels is drawn, back in user units: Skia draws a glyph of under 256
   device pixels from a mask at a quarter of a pixel, and across an axis the text runs along at a whole one (SkStrikeSpec and
   SkGlyphPositionRoundingSpec). */
static void svg_snap_glyph(SvgMatrix m, double ratio, double em, double *x, double *y)
{
    const double det = m.a * m.d - m.b * m.c;
    const double step_x = m.a == 0 ? 1 : 0.25, step_y = m.b == 0 ? 1 : 0.25;
    double dx = (m.a * *x + m.c * *y + m.e) * ratio, dy = (m.b * *x + m.d * *y + m.f) * ratio;

    if (det == 0 || !(em * sqrt(fabs(det)) * ratio < 256)) return;
    dx = floor(dx / step_x + 0.5) * step_x / ratio - m.e;
    dy = floor(dy / step_y + 0.5) * step_y / ratio - m.f;
    *x = (m.d * dx - m.c * dy) / det;
    *y = (m.a * dy - m.b * dx) / det;
}

/* A `text`: §11.9 "Text rendering order"'s glyphs in the order of its characters, each element's painted as a shape of its own
   paint with the whole text's bounding box. */
static void svg_text(SvgWalk *w, const SvgFrame *f, SvgMatrix m)
{
    SvgTextLayout t;
    RasterPath p, one;
    size_t in = 0;
    const double ratio = viewport_device_pixel_ratio(document_active_realm_of(lxb_dom_interface_node(
        lxb_dom_interface_node(f->el)->owner_document)));

    svg_text_layout(f->el, f->style, f->vw, f->vh, sqrt((m.a * m.a + m.b * m.b + m.c * m.c + m.d * m.d) / 2) * ratio, &t);
    raster_path_init(&p);
    raster_path_init(&one);
    for (size_t i = 0, j; i < t.n; i = j) {
        const SvgTextBox *box = &t.box[t.v[i].box];
        const bool shown = css_computed_keyword_is(box->style, "visibility", CSS_KEYWORD_VISIBLE);
        SvgFrame of = *f;

        svg_path_empty(&p);
        for (j = i; j < t.n && t.v[j].box == t.v[i].box; j++) {
            const SvgTextGlyph *g = &t.v[j];
            const double a = g->turn * (M_PI / 180), c = cos(a), s = sin(a);
            const double turn[6] = { c, s, -s, c, g->at_x, g->at_y };
            double x = g->x, y = g->y;

            if (!shown || !(g->em > 0)) continue;
            if (g->turn == 0) {
                svg_snap_glyph(m, ratio, g->em, &x, &y);
                font_metrics_glyph_outline(g->face, g->glyph, g->em, x, y, g->synthesis, &p);
                continue;
            }
            svg_path_empty(&one);
            font_metrics_glyph_outline(g->face, g->glyph, g->em, g->x - g->at_x, g->y - g->at_y, g->synthesis, &one);
            raster_path_append_mapped(&p, one.v, one.n, turn);
        }
        svg_text_groups(w, &t, in, t.v[i].box);
        in = t.v[i].box;
        of.el = box->el;
        of.style = box->style;
        if (p.n != 0) svg_ink(w, &of, m, &p, t.boxed ? t.bbox : NULL, RASTER_FILL_NONZERO);
    }
    svg_text_groups(w, &t, in, 0);
    raster_path_free(&one);
    raster_path_free(&p);
    svg_text_layout_free(&t);
}

/* ---- the walk -------------------------------------------------------------------------------------------- */

/* SVG 2 §8.2 "Computing the equivalent transform of an SVG viewport" for an element at (ex, ey) of size ew × eh
   with `vb`, under its preserveAspectRatio (§8.7: `none | x(Min|Mid|Max)Y(Min|Mid|Max)` and `meet | slice`,
   default `xMidYMid meet`; a value in error is the default). */
static SvgMatrix svg_viewport_transform(lxb_dom_element_t *el, double ex, double ey, double ew, double eh,
                                        const double vb[4])
{
    char *par = svg_attr(el, "preserveAspectRatio");
    int ax = 1, ay = 1;   /* 0 Min, 1 Mid, 2 Max */
    bool none = false, slice = false;
    double sx = ew / vb[2], sy = eh / vb[3], tx, ty;

    if (par != NULL) {
        const char *p = par;
        static const char *const POS[] = { "Min", "Mid", "Max" };
        bool ok = true;
        int nx = 1, ny = 1;

        while (svg_wsp(*p)) p++;
        if (strncmp(p, "none", 4) == 0) {
            none = true;
            p += 4;
        } else if (p[0] == 'x' && strlen(p) >= 8 && p[4] == 'Y') {
            nx = ny = -1;
            for (int i = 0; i < 3; i++) {
                if (strncmp(p + 1, POS[i], 3) == 0) nx = i;
                if (strncmp(p + 5, POS[i], 3) == 0) ny = i;
            }
            ok = nx >= 0 && ny >= 0;
            p += 8;
        } else {
            ok = false;
        }
        while (ok && svg_wsp(*p)) p++;
        if (ok && strncmp(p, "slice", 5) == 0) { slice = true; p += 5; }
        else if (ok && strncmp(p, "meet", 4) == 0) p += 4;
        while (ok && svg_wsp(*p)) p++;
        if (ok && *p == '\0') {
            ax = nx;
            ay = ny;
        } else {
            none = slice = false;
        }
        free(par);
    }
    if (!none) {
        double s = slice ? fmax(sx, sy) : fmin(sx, sy);

        sx = sy = s;
    }
    tx = ex - vb[0] * sx;
    ty = ey - vb[1] * sy;
    if (!none) {
        tx += (ew - vb[2] * sx) * ax / 2.0;
        ty += (eh - vb[3] * sy) * ay / 2.0;
    }
    return sm_translate_scale(tx, ty, sx, sy);
}

/* The element a use element references (SVG 2 §5.5 "The ‘use’ element"): its `href`'s target, NULL when there is
   none. */
static lxb_dom_element_t *svg_use_target(lxb_dom_element_t *use)
{
    char *href = svg_uri_reference_href(use);
    lxb_dom_element_t *found;

    if (href == NULL) return NULL;
    found = svg_uri_reference_target(use, href, strlen(href), SVG_URI_USE);
    free(href);
    return found;
}

/* Whether `a` is `b` or one of its ancestors: a use element referencing either is a circular reference, which
   SVG 2 §5.5 makes an error. */
static bool svg_contains(lxb_dom_element_t *a, lxb_dom_element_t *b)
{
    for (lxb_dom_node_t *n = lxb_dom_interface_node(b); n != NULL; n = n->parent)
        if (n == lxb_dom_interface_node(a)) return true;
    return false;
}

/* SVG 2 §5.6 "Conditional processing": a `switch` renders its first direct child whose conditional processing
   attributes evaluate to true. `requiredExtensions` names no extension this user agent supports unless it is
   empty; `systemLanguage` is true when one of its comma-separated tags is the user's language `en` or begins with
   `en-`, the navigator language this engine reports. */
static bool svg_conditions_true(lxb_dom_element_t *el)
{
    char *ext = svg_attr(el, "requiredExtensions"), *lang = svg_attr(el, "systemLanguage");
    bool ok = true;

    if (ext != NULL) {
        for (const char *p = ext; *p; p++)
            if (!svg_wsp(*p)) ok = false;
        free(ext);
    }
    if (lang != NULL) {
        bool match = false;

        for (char *tok = strtok(lang, ","); tok != NULL; tok = strtok(NULL, ",")) {
            while (svg_wsp(*tok)) tok++;
            if (strncasecmp(tok, "en", 2) == 0 && (tok[2] == '\0' || tok[2] == '-' || svg_wsp(tok[2])))
                match = true;
        }
        ok = ok && match;
        free(lang);
    }
    return ok;
}

/* Pushes `el`'s element children for the walk, last first so the first is taken first (document order is SVG 2
   §5's painting order). */
static void svg_push_children(SvgWalk *w, lxb_dom_element_t *el, const SvgFrame *base)
{
    lxb_dom_node_t *n = lxb_dom_interface_node(el)->last_child;

    for (; n != NULL; n = n->prev) {
        SvgFrame c = *base;

        if (!svg_is_svg_element(n)) continue;
        c.el = lxb_dom_interface_element(n);
        c.style = base->style == base->el ? c.el : css_cascade_pass_instance(c.el, base->style);
        c.exit = false;
        sw_push(w, &c);
    }
}

/* One element entered: its transform, its opacity group, and its content. */
static void svg_enter(SvgWalk *w, SvgFrame f)
{
    lxb_dom_element_t *el = f.el;
    CssDisplay display;
    SvgMatrix local, m;
    CssTransformMatrix t;
    double opacity;

    if (!svg_geometry_renderable(el)) return;
    display = css_computed_display(el);
    if (display.kind == CSS_DISPLAY_BOX && display.keyword == CSS_KEYWORD_NONE) return;
    if (svg_geometry_name_is(el, "image") || svg_geometry_name_is(el, "foreignObject")) {
        DFAILF("SVG 2's `%s` element is not rendered. BUILD it: §12.3 \"The ‘image’ element\" over core/image, §12.4 \"The "
               "‘foreignObject’ element\" as a CSS box", svg_geometry_name_is(el, "image") ? "image" : "foreignObject");
        return;
    }
    t = css_transform_matrix_svg_local(el, NULL, f.vw, f.vh);
    DCHECK(t.p.px == 0 && t.q.px == 0 && t.s.px == 1,
           "an SVG element's transform is projective; css-transforms-2's 3D functions on SVG elements are not "
           "flattened here. BUILD the flattening");
    local = (SvgMatrix){ t.a.px, t.b.px, t.c.px, t.d.px, t.e.px, t.f.px };
    m = sm_mul(f.m, local);
    opacity = css_computed_opacity(f.style);
    if (opacity <= 0) return;
    if (opacity < 1) {
        DisplayMark g;
        SvgFrame exit = f;

        memset(&g, 0, sizeof g);
        g.kind = DISPLAY_MARK_GROUP_BEGIN;
        g.opacity = opacity;
        display_list_append(w->out, &g);
        w->marks++;
        exit.exit = true;
        sw_push(w, &exit);
    }
    if (svg_geometry_is_shape(el)) {
        svg_shape(w, &f, m);
        return;
    }
    if (svg_geometry_name_is(el, "text")) {
        svg_text(w, &f, m);
        return;
    }
    f.m = m;
    if (svg_geometry_name_is(el, "g") || svg_geometry_name_is(el, "a")) {
        svg_push_children(w, el, &f);
    } else if (svg_geometry_name_is(el, "switch")) {
        for (lxb_dom_node_t *n = lxb_dom_interface_node(el)->first_child; n != NULL; n = n->next) {
            if (!svg_is_svg_element(n) || !svg_conditions_true(lxb_dom_interface_element(n))) continue;
            f.style = f.style == f.el ? lxb_dom_interface_element(n)
                                      : css_cascade_pass_instance(lxb_dom_interface_element(n), f.style);
            f.el = lxb_dom_interface_element(n);
            sw_push(w, &f);
            break;
        }
    } else if (svg_geometry_name_is(el, "use")) {
        lxb_dom_element_t *target = svg_use_target(el);
        double x = svg_geometry_length(el, "x", SVG_AXIS_X, f.vw, f.vh, 0);
        double y = svg_geometry_length(el, "y", SVG_AXIS_Y, f.vw, f.vh, 0);

        /* SVG 2 §5.5 "The ‘use’ element": "If the referenced element that results from resolving the URL is not an
           SVG element, then the reference is invalid and the ‘use’ element is in error", as it is for an ancestor. */
        if (target == NULL || !svg_is_svg_element(lxb_dom_interface_node(target)) || svg_contains(target, el) ||
            svg_chain_has(w, f.chain, target))
            return;
        f.m = sm_mul(f.m, sm_translate_scale(x, y, 1, 1));
        f.el = target;
        f.style = css_cascade_pass_instance(target, f.style);
        f.chain = svg_chain_push(w, f.chain, target);
        if (svg_geometry_name_is(target, "symbol")) {
            double vb[4], uw = svg_geometry_size(el, "width", f.vw, f.vh, 100);
            double uh = svg_geometry_size(el, "height", f.vw, f.vh, 100);

            if (svg_geometry_viewbox(target, vb)) {
                if (vb[2] == 0 || vb[3] == 0) return;
                f.m = sm_mul(f.m, svg_viewport_transform(target, 0, 0, uw, uh, vb));
                f.vw = vb[2];
                f.vh = vb[3];
            } else {
                f.vw = uw;
                f.vh = uh;
            }
            svg_push_children(w, target, &f);
            return;
        }
        sw_push(w, &f);
    } else if (svg_geometry_name_is(el, "svg")) {
        double x = svg_geometry_length(el, "x", SVG_AXIS_X, f.vw, f.vh, 0);
        double y = svg_geometry_length(el, "y", SVG_AXIS_Y, f.vw, f.vh, 0);
        double vw = svg_geometry_size(el, "width", f.vw, f.vh, 100);
        double vh = svg_geometry_size(el, "height", f.vw, f.vh, 100), vb[4];

        if (!(vw > 0 && vh > 0)) return;
        /* SVG 2 §8.8 "Establishing a new SVG viewport": the clip is the viewport's rectangle, intersected here as
           its bounding box in client pixels, which is that rectangle under a matrix without rotation or skew. */
        if (f.m.b == 0 && f.m.c == 0) {
            double x0 = f.m.a * x + f.m.e, y0 = f.m.d * y + f.m.f;
            double x1 = f.m.a * (x + vw) + f.m.e, y1 = f.m.d * (y + vh) + f.m.f;

            f.clip[0] = fmax(f.clip[0], fmin(x0, x1));
            f.clip[1] = fmax(f.clip[1], fmin(y0, y1));
            f.clip[2] = fmin(f.clip[2], fmax(x0, x1));
            f.clip[3] = fmin(f.clip[3], fmax(y0, y1));
        } else {
            DFAIL("a nested svg's viewport clip under a rotation or skew is not a client rectangle. BUILD a path "
                  "clip on the display list (css-masking-1 §5's clip path road)");
        }
        if (svg_geometry_viewbox(el, vb)) {
            if (vb[2] == 0 || vb[3] == 0) return;
            f.m = sm_mul(f.m, svg_viewport_transform(el, x, y, vw, vh, vb));
            f.vw = vb[2];
            f.vh = vb[3];
        } else {
            f.m = sm_mul(f.m, sm_translate_scale(x, y, 1, 1));
            f.vw = vw;
            f.vh = vh;
        }
        svg_push_children(w, el, &f);
    }
    /* Any other SVG element (an unknown one, or one whose content model SVG 2 makes non-rendering) renders
       nothing and neither do its children. */
}

/* The content of outermost `svg` element `el` over `box`, whose viewBox is `vb` (NULL for none), stretched to the box whatever
   its preserveAspectRatio where `stretch`. */
/* `el`'s content in `box`: through the viewBox `vb`, or without one at `zoom` pixels to the user unit. */
static size_t svg_paint_root(lxb_dom_element_t *el, const CssPx box[4], const double *vb, bool stretch, double zoom,
                             DisplayList *out)
{
    SvgWalk w = { out, 0, NULL, 0, 0, NULL, 0, 0 };
    SvgFrame root;

    memset(&root, 0, sizeof root);
    root.el = root.style = el;
    root.chain = SVG_NO_CHAIN;
    root.clip[0] = box[0].px;
    root.clip[1] = box[1].px;
    root.clip[2] = box[0].px + box[2].px;
    root.clip[3] = box[1].px + box[3].px;
    if (vb != NULL) {
        if (vb[2] == 0 || vb[3] == 0) return 0;   /* §8.6: "A value of zero disables rendering" */
        root.m = stretch ? sm_translate_scale(box[0].px, box[1].px, box[2].px / vb[2], box[3].px / vb[3])
                         : svg_viewport_transform(el, box[0].px, box[1].px, box[2].px, box[3].px, vb);
        root.vw = vb[2];
        root.vh = vb[3];
    } else {
        root.m = sm_translate_scale(box[0].px, box[1].px, zoom, zoom);
        root.vw = box[2].px / zoom;
        root.vh = box[3].px / zoom;
    }
    svg_push_children(&w, el, &root);
    while (w.n > 0) {
        SvgFrame f = w.v[--w.n];

        if (f.exit) {
            DisplayMark g;

            memset(&g, 0, sizeof g);
            g.kind = DISPLAY_MARK_GROUP_END;
            display_list_append(out, &g);
            w.marks++;
            continue;
        }
        svg_enter(&w, f);
    }
    free(w.v);
    free(w.chain);
    return w.marks;
}

size_t svg_paint_outermost(lxb_dom_element_t *el, const CssPx box[4], DisplayList *out)
{
    double vb[4];

    DCHECK(el != NULL && out != NULL && svg_geometry_name_is(el, "svg") && lxb_dom_interface_node(el)->ns == LXB_NS_SVG,
           "svg_paint_outermost was handed something other than an svg element");
    return svg_paint_root(el, box, svg_geometry_viewbox(el, vb) ? vb : NULL, false, css_effective_zoom(el), out);
}

size_t svg_paint_image(lxb_dom_element_t *root, const ImageNaturalSize *natural, double zoom, const CssPx box[4],
                       DisplayList *out)
{
    double vb[4], opacity;
    bool has_viewbox;
    size_t marks = 0;
    CssColor color;
    DisplayMark m;

    DCHECK(svg_geometry_name_is(root, "svg") && lxb_dom_interface_node(root)->ns == LXB_NS_SVG,
           "an SVG image was painted from a document whose document element is no svg element");
    if (css_computed_display_is(root, CSS_KEYWORD_NONE)) return 0;
    /* The root's background is its canvas's (css-backgrounds-3 §2.11.2), so its opacity does not reach it. */
    if (css_used_color(root, "background-color", &color) && color.a > 0) {
        memset(&m, 0, sizeof m);
        m.kind = DISPLAY_MARK_FILL_RECT;
        m.whole_px = 1;
        for (int i = 0; i < 4; i++) m.rect[i] = display_px(box[i]);
        m.color = color;
        display_list_append(out, &m);
        marks++;
    }
    opacity = css_computed_opacity(root);
    if (opacity <= 0) return marks;
    if (opacity < 1) {
        memset(&m, 0, sizeof m);
        m.kind = DISPLAY_MARK_GROUP_BEGIN;
        m.opacity = opacity;
        display_list_append(out, &m);
        marks++;
    }
    /* Blink's SVGSVGElement::CurrentViewBoxRect: an image with no viewBox and both natural dimensions is scaled as one with the
       viewBox they make, under `preserveAspectRatio: none`. */
    has_viewbox = svg_geometry_viewbox(root, vb);
    if (!has_viewbox && natural->has_width && natural->has_height) {
        if (natural->width > 0 && natural->height > 0) {
            const double own[4] = { 0, 0, natural->width, natural->height };

            marks += svg_paint_root(root, box, own, true, zoom, out);
        }
    } else {
        marks += svg_paint_root(root, box, has_viewbox ? vb : NULL, false, zoom, out);
    }
    if (opacity < 1) {
        memset(&m, 0, sizeof m);
        m.kind = DISPLAY_MARK_GROUP_END;
        display_list_append(out, &m);
        marks++;
    }
    return marks;
}
