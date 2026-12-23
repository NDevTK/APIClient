/* See svg_bounding_box.h. */
#include <math.h>
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "core/css/css_computed_value.h"
#include "core/css/css_display.h"
#include "core/css/css_style_declaration.h"
#include "core/css/css_transform_matrix.h"
#include "core/css/css_length.h"
#include "core/graphics/raster_path.h"
#include "core/layout/svg_bounding_box.h"
#include "core/layout/svg_text_layout.h"
#include "core/svg/svg_geometry.h"
#include "core/svg/svg_length.h"
#include "core/svg/svg_matrix.h"
#include "core/svg/svg_structure.h"
#include <lexbor/core/base.h>   /* lexbor_malloc: the allocator the engine gives its refusal edge */

/* ---- one element ---------------------------------------------------------------------------------------------- */

static bool sb_is(lxb_dom_element_t *el, const char *name) { return svg_geometry_name_is(el, name); }

static bool sb_is_displayed(lxb_dom_element_t *el)
{
    return svg_geometry_renderable(el) && !css_computed_display_is(el, CSS_KEYWORD_NONE);
}

static SvgMatrix sb_own_transform(lxb_dom_element_t *el, double vw, double vh)
{
    const CssTransformMatrix t = css_transform_matrix_svg_local(el, NULL, vw, vh);

    return (SvgMatrix){ t.a.px, t.b.px, t.c.px, t.d.px, t.e.px, t.f.px };
}

/* The place `x`, `y` and the size of `el`'s box, not below zero. */
static bool sb_box(lxb_dom_element_t *el, double vw, double vh, double percent, double out[4])
{
    const double w = fmax(svg_geometry_size(el, "width", vw, vh, percent), 0);
    const double h = fmax(svg_geometry_size(el, "height", vw, vh, percent), 0);

    out[0] = svg_geometry_length(el, "x", SVG_AXIS_X, vw, vh, 0);
    out[1] = svg_geometry_length(el, "y", SVG_AXIS_Y, vw, vh, 0);
    out[2] = out[0] + w;
    out[3] = out[1] + h;
    return w > 0 && h > 0;
}

/* The box of a shape, whose place is one it has where it is not rendered for its size. */
static bool sb_shape(lxb_dom_element_t *el, double vw, double vh, double out[4])
{
    RasterPath p;
    bool any, placed;

    raster_path_init(&p);
    any = svg_geometry_equivalent_path(el, vw, vh, &p) && raster_path_tight_bounds(&p, out);
    placed = any || raster_path_control_bounds(&p, out);
    raster_path_free(&p);
    if (placed) return any;
    if (sb_is(el, "rect")) {
        sb_box(el, vw, vh, 0, out);
    } else if (sb_is(el, "circle") || sb_is(el, "ellipse")) {
        out[0] = out[2] = svg_geometry_length(el, "cx", SVG_AXIS_X, vw, vh, 0);
        out[1] = out[3] = svg_geometry_length(el, "cy", SVG_AXIS_Y, vw, vh, 0);
    }
    return false;
}

/* The box of `el`, a `text` or an element in one, whose user unit is `scale` device pixels. */
static bool sb_text(lxb_dom_element_t *el, double vw, double vh, double scale, double out[4])
{
    lxb_dom_element_t *text = svg_text_layout_text_of(el);
    SvgTextLayout t;
    bool any = false;

    svg_text_layout(text, text, vw, vh, scale, &t);
    for (size_t i = 0; i < t.boxes; i++) {
        if (t.box[i].el != el || !t.box[i].boxed) continue;
        memcpy(out, t.box[i].bbox, sizeof t.box[i].bbox);
        any = true;
    }
    svg_text_layout_free(&t);
    return any;
}

/* ---- containers ----------------------------------------------------------------------------------------------- */

/* A container whose children's boxes are being united, each mapped into its user space. */
typedef struct {
    lxb_dom_element_t *el;
    lxb_dom_node_t *next;        /* the next child to add */
    lxb_dom_element_t *through;  /* the element a `use` renders, in its stead until it is added; NULL for any other */
    SvgMatrix content;           /* the user space of its content in its own */
    SvgMatrix place;             /* its own in its parent's */
    double vw, vh;               /* its content's viewport */
    double scale;                /* a user unit of its content in device pixels */
    bool any;
    double box[4];
} SbFrame;

typedef struct {
    SbFrame *v;
    size_t n, cap;
} SbStack;

/* The content of the viewport a nested `svg`, or a `symbol` in a use element, makes at `box`: false for one that draws none. */
static bool sb_viewport(lxb_dom_element_t *el, const double box[4], SbFrame *f)
{
    double vb[4];
    const double w = box[2] - box[0], h = box[3] - box[1];

    if (!svg_geometry_viewbox(el, vb)) {
        f->content = svg_matrix_translate_scale(box[0], box[1], 1, 1);
        f->vw = w;
        f->vh = h;
        return true;
    }
    if (!(vb[2] > 0 && vb[3] > 0)) return false;
    f->content = svg_geometry_viewport_transform(el, box[0], box[1], w, h, vb);
    f->vw = vb[2];
    f->vh = vb[3];
    return true;
}

/* Whether `target` is being rendered already, which a use element would do inside itself. */
static bool sb_is_circular(const SbStack *s, const lxb_dom_element_t *target)
{
    for (size_t i = 0; i < s->n; i++)
        if (s->v[i].through == target) return true;
    return false;
}

/* How far `m` spreads what it maps, as Blink's SVGLayoutSupport::CalculateScreenFontSizeScalingFactor takes it. */
static double sb_spread(SvgMatrix m) { return sqrt((m.a * m.a + m.b * m.b + m.c * m.c + m.d * m.d) / 2); }

/* Begins container `el`, in a viewport of `vw` by `vh`, placed at `place` in its parent, `scale` device pixels to its user unit. */
static void sb_push(SbStack *s, lxb_dom_element_t *el, double vw, double vh, SvgMatrix place, double scale)
{
    SbFrame f = { .el = el, .next = lxb_dom_interface_node(el)->first_child, .place = place, .vw = vw, .vh = vh,
                  .content = svg_matrix_translate_scale(0, 0, 1, 1) };
    double box[4];

    if (sb_is(el, "use")) {
        lxb_dom_element_t *target = svg_structure_use_target(el);

        sb_box(el, vw, vh, 100, box);
        f.next = NULL;
        if (target != NULL && !sb_is_circular(s, target)) {
            f.through = target;
            f.content = svg_matrix_translate_scale(box[0], box[1], 1, 1);
            if (!sb_is(target, "symbol")) f.next = lxb_dom_interface_node(target);
            else if (sb_viewport(target, box, &f)) f.next = lxb_dom_interface_node(target)->first_child;
        }
    } else if (sb_is(el, "svg")) {
        if (!sb_box(el, vw, vh, 100, box) || !sb_viewport(el, box, &f)) f.next = NULL;
    } else if (sb_is(el, "switch")) {
        lxb_dom_element_t *c = svg_structure_switch_child(el);

        f.next = c == NULL ? NULL : lxb_dom_interface_node(c);
    }
    f.scale = scale * sb_spread(f.content);
    if (s->n == s->cap) {
        s->cap = s->cap != 0 ? s->cap * 2 : 8;
        s->v = lexbor_realloc(s->v, s->cap * sizeof *s->v);
        CHECK(s->v != NULL, "out of memory uniting the boxes of an SVG container");
    }
    s->v[s->n++] = f;
}

/* The node of `f` after `n`: a `use` that renders one element, and a `switch`, have none. */
static lxb_dom_node_t *sb_after(const SbFrame *f, const lxb_dom_node_t *n)
{
    if (sb_is(f->el, "switch") || (f->through != NULL && !sb_is(f->through, "symbol"))) return NULL;
    return n->next;
}

static bool sb_is_container(lxb_dom_element_t *el)
{
    return sb_is(el, "g") || sb_is(el, "a") || sb_is(el, "svg") || sb_is(el, "switch") || sb_is(el, "use");
}

bool svg_object_bounding_box(lxb_dom_element_t *el, double vw, double vh, double scale, double out[4])
{
    SbStack s = { NULL, 0, 0 };
    bool any = false;

    out[0] = out[1] = out[2] = out[3] = 0;
    if (svg_geometry_is_shape(el)) return sb_shape(el, vw, vh, out);
    if (sb_is(el, "image") || sb_is(el, "foreignObject")) return sb_box(el, vw, vh, 0, out);
    if (sb_is(el, "text") || sb_is(el, "tspan") || (sb_is(el, "a") && svg_text_layout_text_of(el) != NULL))
        return sb_text(el, vw, vh, scale, out);
    if (!sb_is_container(el)) return false;
    sb_push(&s, el, vw, vh, svg_matrix_translate_scale(0, 0, 1, 1), scale);
    while (s.n > 0) {
        SbFrame *f = &s.v[s.n - 1];
        lxb_dom_node_t *n = f->next;
        lxb_dom_element_t *c = n != NULL && svg_structure_is_element(n) ? lxb_dom_interface_element(n) : NULL;
        double box[4];
        SvgMatrix m;

        if (n == NULL) {
            const SbFrame done = *f;

            s.n--;
            if (s.n == 0) {
                any = done.any;
                /* The origin of its content where that has no box. */
                if (any) memcpy(out, done.box, sizeof done.box);
                else svg_matrix_map_box(done.content, done.box, out);
            } else if (done.any) {
                svg_matrix_map_box(done.place, done.box, box);
                svg_box_unite(s.v[s.n - 1].box, &s.v[s.n - 1].any, box);
            }
            continue;
        }
        f->next = sb_after(f, n);
        if (c == NULL || !sb_is_displayed(c)) continue;
        m = sb_own_transform(c, f->vw, f->vh);
        scale = f->scale * sb_spread(m);
        m = svg_matrix_mul(f->content, m);
        if (sb_is_container(c)) {
            sb_push(&s, c, f->vw, f->vh, m, scale);
        } else if (svg_object_bounding_box(c, f->vw, f->vh, scale, box)) {
            svg_matrix_map_box(m, box, box);
            svg_box_unite(f->box, &f->any, box);
        }
    }
    free(s.v);
    return any;
}

/* ---- the operands --------------------------------------------------------------------------------------------- */

/* The node after `n` in `root`'s subtree, in tree order; NULL at its end. */
static lxb_dom_node_t *sb_walk(const lxb_dom_node_t *root, lxb_dom_node_t *n)
{
    if (n->first_child != NULL) return n->first_child;
    while (n != root && n->next == NULL) n = n->parent;
    return n == root ? NULL : n->next;
}

bool svg_object_bounding_box_ask(lxb_dom_element_t *el)
{
    lxb_dom_node_t *root = lxb_dom_interface_node(el);

    for (lxb_dom_node_t *n = root; n != NULL; n = sb_walk(root, n)) {
        lxb_dom_element_t *target;

        if (!svg_structure_is_element(n)) continue;
        if (!cssom_style_ask(lxb_dom_interface_element(n))) return false;
        if (!sb_is(lxb_dom_interface_element(n), "use")) continue;
        target = svg_structure_use_target(lxb_dom_interface_element(n));
        for (lxb_dom_node_t *t = target == NULL ? NULL : lxb_dom_interface_node(target); t != NULL;
             t = sb_walk(lxb_dom_interface_node(target), t))
            if (svg_structure_is_element(t) && !cssom_style_ask(lxb_dom_interface_element(t))) return false;
    }
    return true;
}

/* ---- in the outermost svg ------------------------------------------------------------------------------------- */

static lxb_dom_element_t *sb_parent(lxb_dom_element_t *el)
{
    lxb_dom_node_t *p = lxb_dom_interface_node(el)->parent;

    return svg_structure_is_element(p) ? lxb_dom_interface_element(p) : NULL;
}

lxb_dom_element_t *svg_bounding_box_root(lxb_dom_element_t *el)
{
    for (lxb_dom_element_t *p = sb_parent(el); p != NULL; p = sb_parent(el)) el = p;
    return el;
}

bool svg_bounding_box_is_rendered(lxb_dom_element_t *el)
{
    lxb_dom_element_t *p;

    if (!svg_geometry_renderable(el) || (sb_is(el, "tspan") && svg_text_layout_text_of(el) == NULL)) return false;
    for (; (p = sb_parent(el)) != NULL; el = p)
        if (!sb_is_displayed(el) || (sb_is(p, "switch") && svg_structure_switch_child(p) != el)) return false;
    return sb_is(el, "svg");
}

bool svg_bounding_box_corners_ask(lxb_dom_element_t *el)
{
    for (lxb_dom_element_t *p = el; p != NULL; p = sb_parent(p)) {
        if (!cssom_style_ask(p)) return false;
        if (sb_parent(p) != NULL && !svg_geometry_reference_box_ask(p)) return false;
    }
    /* An element of a text is laid out with all of it. */
    return svg_object_bounding_box_ask(svg_text_layout_text_of(el) != NULL ? svg_text_layout_text_of(el) : el);
}

/* The user space of the content of the outermost `svg` `root`, in its content box of `width` by `height`. */
static SvgMatrix sb_root_transform(lxb_dom_element_t *root, double width, double height)
{
    const double zoom = css_effective_zoom(root);
    double vb[4];

    if (!svg_geometry_viewbox(root, vb)) return svg_matrix_translate_scale(0, 0, zoom, zoom);
    if (!(vb[2] > 0 && vb[3] > 0)) return svg_matrix_translate_scale(0, 0, 0, 0);
    return svg_geometry_viewport_transform(root, 0, 0, width, height, vb);
}

void svg_bounding_box_corners(lxb_dom_element_t *el, double width, double height, double ratio, double corner[4][2])
{
    SvgMatrix m = svg_matrix_translate_scale(0, 0, 1, 1);
    lxb_dom_element_t *p = el;
    double box[4], vw, vh;

    DCHECK(sb_parent(el) != NULL, "the corners of an SVG layout box were asked of an outermost svg, which has a CSS box");
    for (; sb_parent(p) != NULL; p = sb_parent(p)) {
        svg_geometry_viewport_size(p, &vw, &vh);
        if (p != el && sb_is(p, "svg")) {
            SbFrame f;
            double at[4];

            sb_box(p, vw, vh, 100, at);
            if (sb_viewport(p, at, &f)) m = svg_matrix_mul(f.content, m);
        }
        /* What is in a text is in its user space. */
        if (svg_text_layout_text_of(p) == NULL || sb_is(p, "text")) m = svg_matrix_mul(sb_own_transform(p, vw, vh), m);
    }
    m = svg_matrix_mul(sb_root_transform(p, width, height), m);
    svg_geometry_viewport_size(el, &vw, &vh);
    (void)svg_object_bounding_box(el, vw, vh, sb_spread(m) * ratio, box);
    for (int k = 0; k < 4; k++) {
        const double x = box[k & 1 ? 2 : 0], y = box[k & 2 ? 3 : 1];

        corner[k][0] = m.a * x + m.c * y + m.e;
        corner[k][1] = m.b * x + m.d * y + m.f;
    }
}
