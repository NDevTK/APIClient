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
#include "core/canvas/canvas_path.h"
#include "core/canvas/svg_path_data.h"
#include "core/css/css_color.h"
#include "core/css/css_computed_value.h"
#include "core/css/css_display.h"
#include "core/css/css_length.h"
#include "core/css/css_transform.h"
#include "core/css/css_transform_matrix.h"
#include "core/dom/element.h"
#include "core/graphics/raster_path.h"
#include "core/graphics/raster_stroke.h"
#include "core/graphics/rasterizer.h"
#include "core/paint/display_list.h"
#include "core/paint/svg_paint.h"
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
    SvgMatrix m;
    double vw, vh;
    double clip[4];          /* x0, y0, x1, y1 */
    bool exit;               /* the frame closes `el`'s opacity group */
    bool via_use;            /* `el` is a use element's referenced element, rendered through it */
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

/* Whether rendering `target` under `chain` would render it inside itself: SVG 2 §5.6's circular reference. */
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

static bool svg_name_is(lxb_dom_element_t *el, const char *name)
{
    size_t len = 0;
    const lxb_char_t *t = lxb_dom_element_local_name(el, &len);

    return t != NULL && len == strlen(name) && memcmp(t, name, len) == 0;
}

static bool svg_is_svg_element(lxb_dom_node_t *n)
{
    return n != NULL && n->type == LXB_DOM_NODE_TYPE_ELEMENT && n->ns == LXB_NS_SVG;
}

/* The value of attribute `name`, NUL-terminated and OWNED, or NULL when absent. */
static char *svg_attr(lxb_dom_element_t *el, const char *name)
{
    lxb_dom_attr_t *a = lxb_dom_element_attr_by_name(el, (const lxb_char_t *)name, strlen(name));
    const lxb_char_t *v;
    size_t len = 0;
    char *s;

    if (a == NULL) return NULL;
    v = lxb_dom_attr_value(a, &len);
    s = lexbor_malloc(len + 1);
    CHECK(s != NULL, "paint: OOM copying an SVG attribute");
    if (len) memcpy(s, v, len);
    s[len] = '\0';
    return s;
}

static bool svg_wsp(char c)
{
    return c == ' ' || c == '\t' || c == '\n' || c == '\f' || c == '\r';
}

/* css-syntax-3's number at `*p` (sign, digits, fraction, exponent), advancing past it; false when there is none. */
static bool svg_number(const char **p, double *out)
{
    const char *s = *p, *q = s;
    char *end;

    if (*q == '+' || *q == '-') q++;
    if (!isdigit((unsigned char)*q) && !(*q == '.' && isdigit((unsigned char)q[1]))) return false;
    while (isdigit((unsigned char)*q)) q++;
    if (*q == '.' && isdigit((unsigned char)q[1])) {
        q++;
        while (isdigit((unsigned char)*q)) q++;
    }
    if ((*q == 'e' || *q == 'E') &&
        (isdigit((unsigned char)q[1]) || ((q[1] == '+' || q[1] == '-') && isdigit((unsigned char)q[2])))) {
        q += 2;
        while (isdigit((unsigned char)*q)) q++;
    }
    *out = strtod(s, &end);
    if (end != q || !isfinite(*out)) return false;
    *p = q;
    return true;
}

typedef enum { SVG_AXIS_X, SVG_AXIS_Y, SVG_AXIS_OTHER } SvgAxis;

/* SVG 2 §8.9 "Units": `text` as a `<length-percentage> | <number>` in user units of `el`, a percentage of the
   nearest viewport's width, height or normalized diagonal by `axis`. False for a value outside the grammar,
   which SVG 2 §4.2 "Attribute syntax" makes an error.
   Named residual: of the font-relative and viewport units only `em` is resolved; the next diff resolves the rest
   through core/css/css_length.h's computed-value road; its absence shows as an SVG geometry attribute in `ex`,
   `rem` or a viewport unit being treated as in error, so its shape is not rendered. */
static bool svg_length(lxb_dom_element_t *el, const char *text, SvgAxis axis, const SvgFrame *f, double *out)
{
    const char *p = text, *unit;
    size_t ulen = 0;
    double n, px;

    while (svg_wsp(*p)) p++;
    if (!svg_number(&p, &n)) return false;
    unit = p;
    while (isalpha((unsigned char)p[ulen]) || p[ulen] == '%') ulen++;
    p += ulen;
    while (svg_wsp(*p)) p++;
    if (*p != '\0') return false;
    if (ulen == 0 || (ulen == 2 && strncasecmp(unit, "px", 2) == 0)) {
        *out = n;
    } else if (ulen == 1 && unit[0] == '%') {
        double basis = axis == SVG_AXIS_X ? f->vw : axis == SVG_AXIS_Y ? f->vh
                                                   : sqrt(f->vw * f->vw + f->vh * f->vh) / sqrt(2.0);
        *out = n / 100.0 * basis;
    } else if (ulen == 2 && strncasecmp(unit, "em", 2) == 0) {
        *out = n * css_font_size_px(el).px;
    } else if (css_length_absolute_px(unit, ulen, n, &px)) {
        *out = px;
    } else {
        return false;
    }
    return isfinite(*out);
}

/* The geometry attribute `name` of `el` in user units, or `dflt` when absent or in error (SVG 2 §4.2: an
   attribute in error takes its initial value, 0 for every one read here). */
static double svg_geometry(lxb_dom_element_t *el, const char *name, SvgAxis axis, const SvgFrame *f, double dflt)
{
    char *s = svg_attr(el, name);
    double v;

    if (s == NULL) return dflt;
    if (!svg_length(el, s, axis, f, &v)) v = dflt;
    free(s);
    return v;
}

/* `width` or `height` of an element §6.6 gives them as presentation attributes on: the computed property, its
   `auto` answered by `dflt_pct` percent of the viewport (SVG 2 §10.2: a rect's is 0; §5.6 and §8.8: a use's and
   a nested svg's 100%). */
static double svg_size(lxb_dom_element_t *el, const char *name, const SvgFrame *f, double dflt_pct)
{
    SvgAxis axis = name[0] == 'w' ? SVG_AXIS_X : SVG_AXIS_Y;
    double basis = axis == SVG_AXIS_X ? f->vw : f->vh;
    CssLength len;

    /* `width` and `height` are length-valued rows, read through the length entry so a viewport-relative value
       is resolved where its environment fact is carried.
       Named residual: the answer is a double, so SVG geometry loses a viewport-relative length's domain here.
       The next diff carries DisplayPx through svg_size and DisplayPath. Its absence shows as an SVG size that
       forks on the viewport taking no arms. */
    if (css_computed_length_is(el, name, CSS_KEYWORD_AUTO)) return dflt_pct / 100.0 * basis;
    len = css_computed_length(el, name);
    switch (len.kind) {
    case CSS_LENGTH_ABSOLUTE:
        return len.px.px;
    case CSS_LENGTH_PERCENTAGE:
    case CSS_LENGTH_CALCULATED:
        /* A percentage of the SVG viewport's width or height. */
        return css_length_resolve_pct(len, css_px(basis)).px;
    case CSS_LENGTH_KEYWORD:
        break;
    }
    DFAILF("the computed `%s` of an SVG element is a keyword other than `auto`, which its row does not admit", name);
    return 0;
}

/* ---- the equivalent path ------------------------------------------------------------------------------- */

/* HTML §4.12.5.1.6's ellipse from `a0` to `a1` as cubic Béziers of at most a quarter turn each, the control
   distance 4/3·tan(Δ/4) along each end's tangent. The display list holds no arc (display_list_add_path). The
   first point is the current point, where SVG 2 §B.2.4's conversion starts the arc. */
static void svg_arc_cubics(RasterPath *p, double cx, double cy, double rx, double ry, double rot, double a0,
                           double a1)
{
    double sweep = a1 - a0, cr = cos(rot), sr = sin(rot);
    int pieces = (int)ceil(fabs(sweep) / (M_PI / 2) - 1e-12);

    if (pieces < 1) pieces = 1;
    for (int i = 0; i < pieces; i++) {
        double t0 = a0 + sweep * i / pieces, t1 = a0 + sweep * (i + 1) / pieces;
        double k = 4.0 / 3.0 * tan((t1 - t0) / 4);
        double x0, y0, x3, y3;
        double d0x = -rx * sin(t0) * cr - ry * cos(t0) * sr, d0y = -rx * sin(t0) * sr + ry * cos(t0) * cr;
        double d1x = -rx * sin(t1) * cr - ry * cos(t1) * sr, d1y = -rx * sin(t1) * sr + ry * cos(t1) * cr;

        canvas_path_ellipse_point(cx, cy, rx, ry, rot, t0, &x0, &y0);
        canvas_path_ellipse_point(cx, cy, rx, ry, rot, t1, &x3, &y3);
        raster_path_bezier_curve_to(p, x0 + k * d0x, y0 + k * d0y, x3 - k * d1x, y3 - k * d1y, x3, y3);
    }
}

static void sp_move(void *u, double x, double y) { raster_path_move_to(u, x, y); }
static void sp_line(void *u, double x, double y) { raster_path_line_to(u, x, y); }
static void sp_quad(void *u, double cx, double cy, double x, double y)
{
    raster_path_quadratic_curve_to(u, cx, cy, x, y);
}
static void sp_cubic(void *u, double c1x, double c1y, double c2x, double c2y, double x, double y)
{
    raster_path_bezier_curve_to(u, c1x, c1y, c2x, c2y, x, y);
}
static void sp_ellipse(void *u, double cx, double cy, double rx, double ry, double rot, double a0, double a1,
                       bool ccw)
{
    (void)ccw;   /* SVG 2 §B.2.4 hands the signed sweep as a1 − a0 */
    svg_arc_cubics(u, cx, cy, rx, ry, rot, a0, a1);
}
static void sp_close(void *u) { raster_path_close_path(u); }

/* SVG 2 §10.6 and §10.7: `points`' `[ <number>+ ]#`, an odd last coordinate dropped. */
static void svg_points(RasterPath *p, const char *s, bool close)
{
    double xy[2];
    int k = 0;
    bool first = true;

    while (*s) {
        while (svg_wsp(*s) || *s == ',') s++;
        if (*s == '\0' || !svg_number(&s, &xy[k])) break;
        if (++k < 2) continue;
        k = 0;
        if (first) raster_path_move_to(p, xy[0], xy[1]);
        else raster_path_line_to(p, xy[0], xy[1]);
        first = false;
    }
    if (close && !first) raster_path_close_path(p);
}

/* `el`'s equivalent path (SVG 2 §9 "Paths" and §10 "Basic Shapes") into `p`, in its user units. False when the
   shape is not rendered (a zero or negative size, or no path data). */
static bool svg_equivalent_path(lxb_dom_element_t *el, const SvgFrame *f, RasterPath *p)
{
    static const SvgPathSink SINK = { sp_move, sp_line, sp_quad, sp_cubic, sp_ellipse, sp_close };

    if (svg_name_is(el, "path")) {
        /* Named residual: SVG 2 §9.3.2 makes `d` a property; the attribute is read, not the computed value. The
           next diff maps the `d` presentation attribute and types the property; its absence shows as a `d`
           declared in a style sheet not changing the shape. */
        char *d = svg_attr(el, "d");

        if (d == NULL) return false;
        svg_path_data_walk(d, &SINK, p);
        free(d);
    } else if (svg_name_is(el, "rect")) {
        double x = svg_geometry(el, "x", SVG_AXIS_X, f, 0), y = svg_geometry(el, "y", SVG_AXIS_Y, f, 0);
        double w = svg_size(el, "width", f, 0), h = svg_size(el, "height", f, 0);
        char *ra = svg_attr(el, "rx"), *rb = svg_attr(el, "ry");
        double rx = 0, ry = 0;
        bool hx = ra != NULL && svg_length(el, ra, SVG_AXIS_X, f, &rx) && rx >= 0;
        bool hy = rb != NULL && svg_length(el, rb, SVG_AXIS_Y, f, &ry) && ry >= 0;

        free(ra);
        free(rb);
        if (!(w > 0 && h > 0)) return false;
        /* §10.2's used rx and ry: an auto one takes the other's value, then each is clamped to half its side */
        if (!hx) rx = hy ? ry : 0;
        if (!hy) ry = hx ? rx : 0;
        if (rx > w / 2) rx = w / 2;
        if (ry > h / 2) ry = h / 2;
        raster_path_move_to(p, x + rx, y);
        raster_path_line_to(p, x + w - rx, y);
        if (rx > 0 && ry > 0) svg_arc_cubics(p, x + w - rx, y + ry, rx, ry, 0, -M_PI / 2, 0);
        raster_path_line_to(p, x + w, y + h - ry);
        if (rx > 0 && ry > 0) svg_arc_cubics(p, x + w - rx, y + h - ry, rx, ry, 0, 0, M_PI / 2);
        raster_path_line_to(p, x + rx, y + h);
        if (rx > 0 && ry > 0) svg_arc_cubics(p, x + rx, y + h - ry, rx, ry, 0, M_PI / 2, M_PI);
        raster_path_line_to(p, x, y + ry);
        if (rx > 0 && ry > 0) svg_arc_cubics(p, x + rx, y + ry, rx, ry, 0, M_PI, 3 * M_PI / 2);
        raster_path_close_path(p);
    } else if (svg_name_is(el, "circle") || svg_name_is(el, "ellipse")) {
        double cx = svg_geometry(el, "cx", SVG_AXIS_X, f, 0), cy = svg_geometry(el, "cy", SVG_AXIS_Y, f, 0);
        double rx, ry;

        if (svg_name_is(el, "circle")) {
            rx = ry = svg_geometry(el, "r", SVG_AXIS_OTHER, f, 0);
        } else {
            char *ra = svg_attr(el, "rx"), *rb = svg_attr(el, "ry");
            bool hx = ra != NULL && svg_length(el, ra, SVG_AXIS_X, f, &rx) && rx >= 0;
            bool hy = rb != NULL && svg_length(el, rb, SVG_AXIS_Y, f, &ry) && ry >= 0;

            free(ra);
            free(rb);
            /* §10.4: an auto radius takes the other's value; both auto disables rendering */
            if (!hx && !hy) return false;
            if (!hx) rx = ry;
            if (!hy) ry = rx;
        }
        if (!(rx > 0 && ry > 0)) return false;
        /* §10.3: from the "3 o'clock" point, clockwise, four quarter arcs and a close */
        raster_path_move_to(p, cx + rx, cy);
        svg_arc_cubics(p, cx, cy, rx, ry, 0, 0, 2 * M_PI);
        raster_path_close_path(p);
    } else if (svg_name_is(el, "line")) {
        raster_path_move_to(p, svg_geometry(el, "x1", SVG_AXIS_X, f, 0), svg_geometry(el, "y1", SVG_AXIS_Y, f, 0));
        raster_path_line_to(p, svg_geometry(el, "x2", SVG_AXIS_X, f, 0), svg_geometry(el, "y2", SVG_AXIS_Y, f, 0));
    } else {
        bool polygon = svg_name_is(el, "polygon");
        char *pts = svg_attr(el, "points");

        DCHECK(polygon || svg_name_is(el, "polyline"), "svg_equivalent_path was asked of a non-shape element");
        if (pts == NULL) return false;
        svg_points(p, pts, polygon);
        free(pts);
    }
    return p->n > 0;
}

/* ---- paint ----------------------------------------------------------------------------------------------- */

/* SVG 2 §13.2 "Specifying paint": the used colour of `el`'s `prop` (fill or stroke) times its `opacity_prop`, in
   sRGB. False for `none`, and for `context-fill` and `context-stroke` outside a marker or a use element's shadow
   tree, which reference no paint. */
static bool svg_paint_color(lxb_dom_element_t *el, const char *prop, const char *opacity_prop, CssColor *out)
{
    char *v = css_computed_value(el, prop), *o;
    CssColor current;
    bool ok;
    size_t len;

    DCHECKF(v != NULL, "the computed `%s` came back as no value; its registry row has an initial value", prop);
    if (strcmp(v, "none") == 0 || strcmp(v, "context-fill") == 0 || strcmp(v, "context-stroke") == 0) {
        free(v);
        return false;
    }
    if (strncmp(v, "url(", 4) == 0) {
        DFAILF("`%s: %s`: SVG 2 §13.2's paint servers (linear and radial gradients, patterns) are not built. BUILD "
               "§14 \"Paint Servers\" as a display list paint; until then the fallback paints", prop, v);
        const char *fb = strstr(v, "\") ");
        char *rest;

        if (fb == NULL || strcmp(fb + 3, "none") == 0) {
            free(v);
            return false;
        }
        len = strlen(fb + 3);
        rest = lexbor_malloc(len + 1);
        CHECK(rest != NULL, "paint: OOM copying a paint fallback");
        memcpy(rest, fb + 3, len + 1);
        free(v);
        v = rest;
    }
    ok = css_used_color(el, "color", &current);
    DCHECK(ok, "the used `color` of an SVG element came back as none; CSSOM §9 derives one for every element");
    ok = css_color_parse_in(v, strlen(v), &current, out);
    DCHECKF(ok, "the computed `%s: %s` is not a <color>; lexbor's row typed it as one", prop, v);
    free(v);
    if (!ok) return false;
    css_color_convert(out, CSS_COLOR_SPACE_SRGB);
    o = css_computed_value(el, opacity_prop);
    DCHECKF(o != NULL, "the computed `%s` came back as no value", opacity_prop);
    out->a *= strtod(o, NULL);
    free(o);
    if (out->a < 0) out->a = 0;
    if (out->a > 1) out->a = 1;
    return out->a > 0;
}

static bool svg_kw(lxb_dom_element_t *el, const char *prop, const char *kw)
{
    char *v = css_computed_value(el, prop);
    bool is = v != NULL && strcmp(v, kw) == 0;

    free(v);
    return is;
}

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
    char *save = NULL, *tok;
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
    for (tok = strtok_r(list, ", ", &save); tok != NULL; tok = strtok_r(NULL, ", ", &save)) {
        double d;

        if (!svg_length(el, tok, SVG_AXIS_OTHER, f, &d) || d < 0) {
            DFAILF("the computed stroke-dasharray item `%s` is not a non-negative length", tok);
            n = 0;
            break;
        }
        if (n == cap) {
            double *g = lexbor_realloc(v, (dp->ops + (cap *= 2)) * sizeof *v);

            CHECK(g != NULL, "paint: OOM growing a dash list");
            v = g;
        }
        v[dp->ops + n++] = d;
        sum += d;
    }
    if (!svg_length(el, off, SVG_AXIS_OTHER, f, &offset))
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

/* A shape: §13.8 "Controlling paint operation order"'s normal order, fill then stroke. */
static void svg_shape(SvgWalk *w, lxb_dom_element_t *el, const SvgFrame *f, SvgMatrix m)
{
    RasterPath p;
    DisplayPath dp;
    CssColor color;

    if (!css_computed_keyword_is(el, "visibility", CSS_KEYWORD_VISIBLE)) return;
    raster_path_init(&p);
    if (!svg_equivalent_path(el, f, &p)) {
        raster_path_free(&p);
        return;
    }
    memset(&dp, 0, sizeof dp);
    dp.v = p.v;
    dp.ops = (uint32_t)p.n;
    dp.m[0] = m.a; dp.m[1] = m.b; dp.m[2] = m.c; dp.m[3] = m.d; dp.m[4] = m.e; dp.m[5] = m.f;
    if (svg_paint_color(el, "fill", "fill-opacity", &color)) {
        dp.stroke = 0;
        dp.fill_rule = svg_kw(el, "fill-rule", "evenodd") ? RASTER_FILL_EVENODD : RASTER_FILL_NONZERO;
        svg_mark(w, f, &dp, &color);
    }
    if (svg_paint_color(el, "stroke", "stroke-opacity", &color)) {
        char *sw = css_computed_value(el, "stroke-width"), *ml = css_computed_value(el, "stroke-miterlimit");
        double width = 0, limit = strtod(ml, NULL);

        if (!svg_length(el, sw, SVG_AXIS_OTHER, f, &width))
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
            svg_mark(w, f, &dp, &color);
            if (dp.v != p.v) free(dp.v);
        }
    }
    raster_path_free(&p);
}

/* ---- the walk -------------------------------------------------------------------------------------------- */

/* SVG 2 §8.6 "The ‘viewBox’ attribute": four numbers separated by whitespace and/or a comma. False when absent or
   in error (a negative size invalidates it). */
static bool svg_viewbox(lxb_dom_element_t *el, double vb[4])
{
    char *s = svg_attr(el, "viewBox");
    const char *p = s;
    bool ok = s != NULL;

    for (int i = 0; ok && i < 4; i++) {
        while (svg_wsp(*p)) p++;
        if (i > 0 && *p == ',') {
            p++;
            while (svg_wsp(*p)) p++;
        }
        ok = svg_number(&p, &vb[i]);
    }
    if (ok) {
        while (svg_wsp(*p)) p++;
        ok = *p == '\0' && vb[2] >= 0 && vb[3] >= 0;
    }
    free(s);
    return ok;
}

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

/* The element a use element references (SVG 2 §5.6 "The ‘use’ element"): `href`, or `xlink:href` without one,
   naming an element of the same document by its fragment. NULL when there is none.
   Named residual: a reference into another document is not fetched. The next diff fetches the external resource
   document through core/loader/ and renders the element there; its absence shows as an SVG sprite icon
   (`<use href="sprite.svg#icon">`) rendering nothing. */
static lxb_dom_element_t *svg_use_target(lxb_dom_element_t *use)
{
    char *href = svg_attr(use, "href");
    lxb_dom_node_t *n;
    lxb_dom_element_t *found = NULL;
    size_t klen;

    if (href == NULL) href = svg_attr(use, "xlink:href");
    if (href == NULL) return NULL;
    if (href[0] != '#') {
        DFAILF("a use element references `%s` in another document; SVG 2 §5.6's external references are not "
               "fetched. BUILD the resource document fetch and render its element", href);
        free(href);
        return NULL;
    }
    klen = strlen(href + 1);
    n = lxb_dom_interface_node(lxb_dom_document_element(lxb_dom_interface_node(use)->owner_document));
    while (n != NULL && found == NULL) {
        if (n->type == LXB_DOM_NODE_TYPE_ELEMENT) {
            size_t len = 0;
            const lxb_char_t *id = element_id_bytes(lxb_dom_interface_element(n), &len);

            if (id != NULL && len == klen && memcmp(id, href + 1, klen) == 0) found = lxb_dom_interface_element(n);
        }
        if (n->first_child != NULL) {
            n = n->first_child;
            continue;
        }
        while (n != NULL && n->next == NULL) n = n->parent;
        if (n != NULL) n = n->next;
    }
    free(href);
    return found;
}

/* Whether `a` is `b` or one of its ancestors: a use element referencing either is a circular reference, which
   SVG 2 §5.6 makes an error. */
static bool svg_contains(lxb_dom_element_t *a, lxb_dom_element_t *b)
{
    for (lxb_dom_node_t *n = lxb_dom_interface_node(b); n != NULL; n = n->parent)
        if (n == lxb_dom_interface_node(a)) return true;
    return false;
}

/* SVG 2 §6.8 "User agent style sheet"'s never-rendered elements (`display: none !important`), the elements whose
   rendering is a use element's alone (`symbol`), and the animation and descriptive elements, which render
   nothing.
   Named residual: the user agent style sheet's rule is applied here rather than in the cascade's UA origin; the
   next diff adds SVG 2 §6.8's sheet to that origin; its absence shows as getComputedStyle answering `inline` for
   the display of a `defs` element. */
static bool svg_never_rendered(lxb_dom_element_t *el)
{
    static const char *const NAMES[] = { "defs", "clipPath", "mask", "marker", "pattern", "linearGradient",
                                         "radialGradient", "desc", "title", "metadata", "script", "style",
                                         "symbol", "animate", "animateMotion", "animateTransform", "set",
                                         "mpath", "view", "filter", "stop", NULL };

    for (const char *const *n = NAMES; *n != NULL; n++)
        if (svg_name_is(el, *n)) return true;
    return false;
}

/* SVG 2 §5.7 "Conditional processing": a `switch` renders its first direct child whose conditional processing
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

static bool svg_is_shape(lxb_dom_element_t *el)
{
    static const char *const NAMES[] = { "path", "rect", "circle", "ellipse", "line", "polyline", "polygon", NULL };

    for (const char *const *n = NAMES; *n != NULL; n++)
        if (svg_name_is(el, *n)) return true;
    return false;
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
        c.exit = false;
        c.via_use = false;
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

    if (svg_never_rendered(el) && !(f.via_use && svg_name_is(el, "symbol"))) return;
    display = css_computed_display(el);
    if (display.kind == CSS_DISPLAY_BOX && display.keyword == CSS_KEYWORD_NONE) return;
    if (svg_name_is(el, "text") || svg_name_is(el, "image") || svg_name_is(el, "foreignObject")) {
        DFAILF("SVG 2's `%s` element is not rendered. BUILD it: §11 \"Text\" over core/layout's text runs, §12.3 "
               "\"The ‘image’ element\" over core/image, §12.4 \"The ‘foreignObject’ element\" as a CSS box",
               svg_name_is(el, "text") ? "text" : svg_name_is(el, "image") ? "image" : "foreignObject");
        return;
    }
    t = css_transform_matrix_svg_local(el);
    DCHECK(t.p.px == 0 && t.q.px == 0 && t.s.px == 1,
           "an SVG element's transform is projective; css-transforms-2's 3D functions on SVG elements are not "
           "flattened here. BUILD the flattening");
    local = (SvgMatrix){ t.a.px, t.b.px, t.c.px, t.d.px, t.e.px, t.f.px };
    m = sm_mul(f.m, local);
    opacity = css_computed_opacity(el);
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
    if (svg_is_shape(el)) {
        svg_shape(w, el, &f, m);
        return;
    }
    f.m = m;
    if (svg_name_is(el, "g") || svg_name_is(el, "a")) {
        svg_push_children(w, el, &f);
    } else if (svg_name_is(el, "switch")) {
        for (lxb_dom_node_t *n = lxb_dom_interface_node(el)->first_child; n != NULL; n = n->next) {
            if (!svg_is_svg_element(n) || !svg_conditions_true(lxb_dom_interface_element(n))) continue;
            f.el = lxb_dom_interface_element(n);
            sw_push(w, &f);
            break;
        }
    } else if (svg_name_is(el, "use")) {
        lxb_dom_element_t *target = svg_use_target(el);
        double x = svg_geometry(el, "x", SVG_AXIS_X, &f, 0), y = svg_geometry(el, "y", SVG_AXIS_Y, &f, 0);

        if (target == NULL || svg_contains(target, el) || svg_chain_has(w, f.chain, target)) return;
        f.m = sm_mul(f.m, sm_translate_scale(x, y, 1, 1));
        f.el = target;
        f.via_use = true;
        f.chain = svg_chain_push(w, f.chain, target);
        /* Named residual: the referenced element is rendered with its own computed style, where SVG 2 §5.6 clones
           it into a shadow tree that inherits from the use element. The next diff builds that shadow tree; its
           absence shows as a referenced element taking its own ancestors' fill rather than the use element's. */
        if (svg_name_is(target, "symbol")) {
            double vb[4], uw = svg_size(el, "width", &f, 100), uh = svg_size(el, "height", &f, 100);

            if (svg_viewbox(target, vb)) {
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
    } else if (svg_name_is(el, "svg")) {
        double x = svg_geometry(el, "x", SVG_AXIS_X, &f, 0), y = svg_geometry(el, "y", SVG_AXIS_Y, &f, 0);
        double vw = svg_size(el, "width", &f, 100), vh = svg_size(el, "height", &f, 100), vb[4];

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
        if (svg_viewbox(el, vb)) {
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

size_t svg_paint_outermost(lxb_dom_element_t *el, const CssPx box[4], DisplayList *out)
{
    SvgWalk w = { out, 0, NULL, 0, 0, NULL, 0, 0 };
    SvgFrame root;
    double vb[4];

    DCHECK(el != NULL && out != NULL && svg_name_is(el, "svg") && lxb_dom_interface_node(el)->ns == LXB_NS_SVG,
           "svg_paint_outermost was handed something other than an svg element");
    memset(&root, 0, sizeof root);
    root.el = el;
    root.chain = SVG_NO_CHAIN;
    root.clip[0] = box[0].px;
    root.clip[1] = box[1].px;
    root.clip[2] = box[0].px + box[2].px;
    root.clip[3] = box[1].px + box[3].px;
    if (svg_viewbox(el, vb)) {
        if (vb[2] == 0 || vb[3] == 0) return 0;   /* §8.6: "A value of zero disables rendering" */
        root.m = svg_viewport_transform(el, box[0].px, box[1].px, box[2].px, box[3].px, vb);
        root.vw = vb[2];
        root.vh = vb[3];
    } else {
        root.m = sm_translate_scale(box[0].px, box[1].px, 1, 1);
        root.vw = box[2].px;
        root.vh = box[3].px;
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
