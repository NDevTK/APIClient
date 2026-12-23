/* SVG 2's geometry of an element in its user coordinate system. See svg_geometry.h. */
#include <math.h>
#include <stdbool.h>
#include <stdlib.h>
#include <string.h>

#include <lexbor/dom/interfaces/element.h>
#include <lexbor/dom/interfaces/node.h>

#include "check.h"
#include "core/canvas/canvas_path.h"
#include "core/canvas/svg_path_data.h"
#include "core/css/css_computed_value.h"
#include "core/css/css_display.h"
#include "core/css/css_length.h"
#include "core/css/css_style_declaration.h"
#include "core/css/css_transform_matrix.h"
#include "core/graphics/raster_path.h"
#include "core/layout/used_value.h"
#include "core/svg/svg_geometry.h"
#include "core/svg/svg_length.h"

bool svg_geometry_name_is(lxb_dom_element_t *el, const char *name)
{
    size_t len = 0;
    const lxb_char_t *t = lxb_dom_element_local_name(el, &len);

    return t != NULL && len == strlen(name) && memcmp(t, name, len) == 0;
}

/* The geometry attribute `name` of `el` in user units, or `dflt` when absent or in error (SVG 2 §4.2: an
   attribute in error takes its initial value, 0 for every one read here). */
double svg_geometry_length(lxb_dom_element_t *el, const char *name, SvgAxis axis, double vw, double vh, double dflt)
{
    char *s = svg_attr(el, name);
    double v;

    if (s == NULL) return dflt;
    if (!svg_length(el, s, axis, vw, vh, &v)) v = dflt;
    free(s);
    return v;
}

/* `width` or `height` of an element §6.6 gives them as presentation attributes on: the computed property, its
   `auto` answered by `dflt_pct` percent of the viewport (SVG 2 §10.2: a rect's is 0; §5.6 and §8.8: a use's and
   a nested svg's 100%). */
double svg_geometry_size(lxb_dom_element_t *el, const char *name, double vw, double vh, double dflt_pct)
{
    SvgAxis axis = name[0] == 'w' ? SVG_AXIS_X : SVG_AXIS_Y;
    double basis = axis == SVG_AXIS_X ? vw : vh;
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

void svg_geometry_path_data(const char *d, RasterPath *p)
{
    static const SvgPathSink SINK = { sp_move, sp_line, sp_quad, sp_cubic, sp_ellipse, sp_close };

    svg_path_data_walk(d, &SINK, p);
}

/* `el`'s equivalent path (SVG 2 §9 "Paths" and §10 "Basic Shapes") into `p`, in its user units. False when the
   shape is not rendered (a zero or negative size, or no path data). */
bool svg_geometry_equivalent_path(lxb_dom_element_t *el, double vw, double vh, RasterPath *p)
{
    if (svg_geometry_name_is(el, "path")) {
        /* Named residual: SVG 2 §9.3.2 makes `d` a property; the attribute is read, not the computed value. The
           next diff maps the `d` presentation attribute and types the property; its absence shows as a `d`
           declared in a style sheet not changing the shape. */
        char *d = svg_attr(el, "d");

        if (d == NULL) return false;
        svg_geometry_path_data(d, p);
        free(d);
    } else if (svg_geometry_name_is(el, "rect")) {
        double x = svg_geometry_length(el, "x", SVG_AXIS_X, vw, vh, 0), y = svg_geometry_length(el, "y", SVG_AXIS_Y, vw, vh, 0);
        double w = svg_geometry_size(el, "width", vw, vh, 0), h = svg_geometry_size(el, "height", vw, vh, 0);
        char *ra = svg_attr(el, "rx"), *rb = svg_attr(el, "ry");
        double rx = 0, ry = 0;
        bool hx = ra != NULL && svg_length(el, ra, SVG_AXIS_X, vw, vh, &rx) && rx >= 0;
        bool hy = rb != NULL && svg_length(el, rb, SVG_AXIS_Y, vw, vh, &ry) && ry >= 0;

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
    } else if (svg_geometry_name_is(el, "circle") || svg_geometry_name_is(el, "ellipse")) {
        double cx = svg_geometry_length(el, "cx", SVG_AXIS_X, vw, vh, 0), cy = svg_geometry_length(el, "cy", SVG_AXIS_Y, vw, vh, 0);
        double rx, ry;

        if (svg_geometry_name_is(el, "circle")) {
            rx = ry = svg_geometry_length(el, "r", SVG_AXIS_OTHER, vw, vh, 0);
        } else {
            char *ra = svg_attr(el, "rx"), *rb = svg_attr(el, "ry");
            bool hx = ra != NULL && svg_length(el, ra, SVG_AXIS_X, vw, vh, &rx) && rx >= 0;
            bool hy = rb != NULL && svg_length(el, rb, SVG_AXIS_Y, vw, vh, &ry) && ry >= 0;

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
    } else if (svg_geometry_name_is(el, "line")) {
        raster_path_move_to(p, svg_geometry_length(el, "x1", SVG_AXIS_X, vw, vh, 0), svg_geometry_length(el, "y1", SVG_AXIS_Y, vw, vh, 0));
        raster_path_line_to(p, svg_geometry_length(el, "x2", SVG_AXIS_X, vw, vh, 0), svg_geometry_length(el, "y2", SVG_AXIS_Y, vw, vh, 0));
    } else {
        bool polygon = svg_geometry_name_is(el, "polygon");
        char *pts = svg_attr(el, "points");

        DCHECK(polygon || svg_geometry_name_is(el, "polyline"), "svg_equivalent_path was asked of a non-shape element");
        if (pts == NULL) return false;
        svg_points(p, pts, polygon);
        free(pts);
    }
    return p->n > 0;
}

/* SVG 2 §8.6 "The ‘viewBox’ attribute": four numbers separated by whitespace and/or a comma. False when absent or
   in error (a negative size invalidates it). */
bool svg_geometry_viewbox(lxb_dom_element_t *el, double vb[4])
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

/* SVG 2 §3.2.1 "Definitions"' renderable element: "‘a’, ‘circle’, ‘ellipse’, ‘foreignObject’, ‘g’, ‘image’,
   ‘line’, ‘path’, ‘polygon’, ‘polyline’, ‘rect’, ‘svg’, ‘switch’, ‘text’, ‘textPath’, ‘tspan’ and ‘use’; it also
   includes a ‘symbol’ element that is the instance root of a use-element shadow tree", which this engine does not
   build (svg_paint.c renders a referenced symbol's children). Every other element, a never-rendered one, an
   animation or filter primitive element, or an unknown one, is not rendered (§3.2.2), nor are its descendants.
   Named residual: SVG 2 §6.8 "User agent style sheet"'s `display: none` on the never-rendered elements is not in
   the cascade's UA origin; the next diff adds that sheet; its absence shows as getComputedStyle answering
   `inline` for the display of a `defs` element. */
bool svg_geometry_renderable(lxb_dom_element_t *el)
{
    static const char *const NAMES[] = { "a", "circle", "ellipse", "foreignObject", "g", "image", "line", "path",
                                         "polygon", "polyline", "rect", "svg", "switch", "text", "textPath",
                                         "tspan", "use", NULL };

    DCHECK(lxb_dom_interface_node(el)->ns == LXB_NS_SVG, "SVG 2's renderable element was asked of an element "
                                                         "outside the SVG namespace");
    for (const char *const *n = NAMES; *n != NULL; n++)
        if (svg_geometry_name_is(el, *n)) return true;
    return false;
}

bool svg_geometry_is_shape(lxb_dom_element_t *el)
{
    static const char *const NAMES[] = { "path", "rect", "circle", "ellipse", "line", "polyline", "polygon", NULL };

    for (const char *const *n = NAMES; *n != NULL; n++)
        if (svg_geometry_name_is(el, *n)) return true;
    return false;
}


/* The nearest `svg` ancestor of `el`, whose viewport SVG 2 §8.9 resolves `el`'s percentages against; NULL, after
   the refusal, for one inside a `symbol`, whose viewport is each referencing use element's. */
static lxb_dom_element_t *svg_nearest_viewport(lxb_dom_element_t *el)
{
    lxb_dom_node_t *n;

    for (n = lxb_dom_interface_node(el)->parent; n != NULL && n->type == LXB_DOM_NODE_TYPE_ELEMENT; n = n->parent) {
        lxb_dom_element_t *a = lxb_dom_interface_element(n);

        if (n->ns != LXB_NS_SVG) break;
        if (svg_geometry_name_is(a, "svg")) return a;
        if (svg_geometry_name_is(a, "symbol")) {
            DFAIL("SVG 2 §8.9: an element inside a symbol has the viewport of each use element that references it. "
                  "BUILD the use element's shadow tree (SVG 2 §5.5.1) so the element's viewport is its instance's");
            return NULL;
        }
    }
    DFAIL("SVG 2 §8.9: an SVG element's viewport was asked of one with no svg ancestor. Its callers ask only of "
          "elements under an outermost svg");
    return NULL;
}

static bool svg_is_outermost(lxb_dom_element_t *svg)
{
    lxb_dom_node_t *p = lxb_dom_interface_node(svg)->parent;

    return p == NULL || p->type != LXB_DOM_NODE_TYPE_ELEMENT || p->ns != LXB_NS_SVG;
}

/* SVG 2 §8.9's viewport size of viewport element `v` in the user units of its content. */
static void svg_viewport_of(lxb_dom_element_t *v, double *vw, double *vh)
{
    double vb[4], pw, ph;

    if (svg_geometry_viewbox(v, vb) && vb[2] > 0 && vb[3] > 0) {
        *vw = vb[2];
        *vh = vb[3];
        return;
    }
    if (svg_is_outermost(v)) {
        /* SVG 2 §8.12: the outermost svg's viewport is its CSS content box. */
        *vw = used_value_content_px(v, false).px;
        *vh = used_value_content_px(v, true).px;
        return;
    }
    svg_geometry_viewport_size(v, &pw, &ph);
    *vw = svg_geometry_size(v, "width", pw, ph, 100);
    *vh = svg_geometry_size(v, "height", pw, ph, 100);
}

void svg_geometry_viewport_size(lxb_dom_element_t *el, double *vw, double *vh)
{
    lxb_dom_element_t *v = svg_nearest_viewport(el);

    *vw = *vh = 0;
    if (v != NULL) svg_viewport_of(v, vw, vh);
}

/* Whether the styles a group's object bounding box reads, its SVG descendants', can be read now. */
static bool svg_subtree_style_ask(lxb_dom_element_t *el)
{
    lxb_dom_node_t *n;

    for (n = lxb_dom_interface_node(el)->first_child; n != NULL; n = n->next) {
        if (n->type != LXB_DOM_NODE_TYPE_ELEMENT || n->ns != LXB_NS_SVG) continue;
        if (!cssom_style_ask(lxb_dom_interface_element(n)) || !svg_subtree_style_ask(lxb_dom_interface_element(n)))
            return false;
    }
    return true;
}

bool svg_geometry_reference_box_ask(lxb_dom_element_t *el)
{
    lxb_dom_element_t *v = svg_nearest_viewport(el);
    double vb[4];
    CssPx unused;
    char *kw;
    bool view;

    /* The viewport chain: a nested svg's computed width and height, up to a viewBox or the outermost content
       box. */
    while (v != NULL && !(svg_geometry_viewbox(v, vb) && vb[2] > 0 && vb[3] > 0)) {
        if (svg_is_outermost(v)) {
            if (!used_value_content_ask(v, false, &unused) || !used_value_content_ask(v, true, &unused))
                return false;
            break;
        }
        if (!cssom_style_ask(v)) return false;
        v = svg_nearest_viewport(v);
    }
    if (!cssom_style_ask(el)) return false;
    kw = css_computed_value(el, "transform-box");
    view = kw != NULL && strcmp(kw, "view-box") == 0;
    free(kw);
    return view || svg_subtree_style_ask(el);
}

/* SVG 2 §8.10's object bounding box of `el` as x0, y0, x1, y1 in its user units, or false for an element with no
   geometry. A shape's is the tight bounds of its fill geometry; a `g` or an `a`'s is the union of its rendered
   children's, each mapped through the child's own transform. */
static bool svg_object_bounding_box(lxb_dom_element_t *el, double vw, double vh, double out[4])
{
    lxb_dom_node_t *n;
    bool any = false;

    if (svg_geometry_is_shape(el)) {
        RasterPath p;

        raster_path_init(&p);
        any = svg_geometry_equivalent_path(el, vw, vh, &p) && raster_path_tight_bounds(&p, out);
        raster_path_free(&p);
        return any;
    }
    if (!svg_geometry_name_is(el, "g") && !svg_geometry_name_is(el, "a")) {
        DFAILF("SVG 2 §8.10's object bounding box of a `%s` element. BUILD it beside the shapes' and the groups'",
               lxb_dom_element_local_name(el, NULL));
        return false;
    }
    for (n = lxb_dom_interface_node(el)->first_child; n != NULL; n = n->next) {
        lxb_dom_element_t *c;
        CssDisplay d;
        CssTransformMatrix m;
        double b[4];
        int k;

        if (n->type != LXB_DOM_NODE_TYPE_ELEMENT || n->ns != LXB_NS_SVG) continue;
        c = lxb_dom_interface_element(n);
        d = css_computed_display(c);
        if (!svg_geometry_renderable(c) || (d.kind == CSS_DISPLAY_BOX && d.keyword == CSS_KEYWORD_NONE)) continue;
        if (!svg_object_bounding_box(c, vw, vh, b)) continue;
        m = css_transform_matrix_svg_local(c, NULL, vw, vh);
        for (k = 0; k < 4; k++) {
            double x = b[k & 1 ? 2 : 0], y = b[k & 2 ? 3 : 1];
            double tx = m.a.px * x + m.c.px * y + m.e.px, ty = m.b.px * x + m.d.px * y + m.f.px;

            if (!any) {
                out[0] = out[2] = tx;
                out[1] = out[3] = ty;
                any = true;
            }
            out[0] = fmin(out[0], tx);
            out[1] = fmin(out[1], ty);
            out[2] = fmax(out[2], tx);
            out[3] = fmax(out[3], ty);
        }
    }
    return any;
}

void svg_geometry_reference_box(lxb_dom_element_t *el, double vw, double vh, double box[4])
{
    char *kw = css_computed_value(el, "transform-box");
    double b[4];
    bool fill;

    DCHECK(kw != NULL, "css-transforms-1 §5's computed `transform-box` came back as no value; its row derives one");
    box[0] = box[1] = box[2] = box[3] = 0;
    if (strcmp(kw, "view-box") == 0) {
        /* "Uses the nearest SVG viewport as reference box", "positioned at the origin of the coordinate system
           established by the viewBox attribute" (Chrome 155.0.8059.84 places it at user space's origin whatever
           the viewBox's min-x and min-y, css19-chrome/tb2 in the lane scratchpad). */
        box[2] = vw;
        box[3] = vh;
        free(kw);
        return;
    }
    /* "For SVG elements without associated CSS layout box, the used value for content-box is fill-box and for
       border-box is stroke-box." */
    fill = strcmp(kw, "fill-box") == 0 || strcmp(kw, "content-box") == 0;
    free(kw);
    if (!fill) {
        char *stroke = css_computed_value(el, "stroke");

        /* §8.10's stroke bounding box is the fill's where no stroke is painted. */
        if (stroke == NULL || strcmp(stroke, "none") != 0)
            DFAIL("css-transforms-1 §5's stroke-box of a stroked SVG element is SVG 2 §8.10's stroke bounding box. "
                  "BUILD it from the stroke's outline");
        free(stroke);
    }
    if (svg_object_bounding_box(el, vw, vh, b)) {
        box[0] = b[0];
        box[1] = b[1];
        box[2] = b[2] - b[0];
        box[3] = b[3] - b[1];
    }
}
