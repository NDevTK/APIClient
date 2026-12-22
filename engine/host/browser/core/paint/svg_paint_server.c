/* SVG 2 §14 "Paint Servers"' gradients. See svg_paint_server.h. */
#include <math.h>
#include <stdlib.h>
#include <string.h>

#include <lexbor/dom/interfaces/element.h>
#include <lexbor/dom/interfaces/node.h>

#include "check.h"
#include "core/css/css_computed_value.h"
#include "core/css/css_transform_matrix.h"
#include "core/paint/svg_paint_server.h"
#include "core/svg/svg_length.h"
#include "core/svg/svg_uri_reference.h"
#include <lexbor/core/base.h>   /* lexbor_malloc: the allocator the engine gives its refusal edge */

static bool sps_named(lxb_dom_element_t *el, const char *name)
{
    size_t len = 0;
    const lxb_char_t *t = lxb_dom_element_local_name(el, &len);

    return lxb_dom_interface_node(el)->ns == LXB_NS_SVG && t != NULL && len == strlen(name) &&
           memcmp(t, name, len) == 0;
}

static bool sps_is_gradient(lxb_dom_element_t *el)
{
    return sps_named(el, "linearGradient") || sps_named(el, "radialGradient");
}

/* The geometry attributes §14.2.2.1 and §14.2.3.1 copy from a template, in SvgGradient's `v` order for the kind. */
static const char *const LINEAR_ATTRS[4] = { "x1", "y1", "x2", "y2" };
static const char *const RADIAL_ATTRS[6] = { "cx", "cy", "r", "fx", "fy", "fr" };

/* The attributes §14.1.1's templating collects, each taken from the first element of the `href` chain that
   specifies it: an attribute's text (owned) or NULL. */
typedef struct {
    char *geometry[6];
    char *units;
    char *spread;
    lxb_dom_element_t *transform;   /* the element whose gradientTransform applies */
    lxb_dom_element_t *stops;       /* the element whose stop children are the gradient's */
} SpsAttributes;

/* Whether `el` has a child element other than §1.6's descriptive elements (`desc`, `title`, `metadata`), which is
   §14.1.1's test for whether its own child content, rather than its template's, is the gradient's. */
static bool sps_has_content(lxb_dom_element_t *el)
{
    for (lxb_dom_node_t *n = lxb_dom_interface_node(el)->first_child; n != NULL; n = n->next) {
        lxb_dom_element_t *c;

        if (n->type != LXB_DOM_NODE_TYPE_ELEMENT) continue;
        c = lxb_dom_interface_element(n);
        if (!sps_named(c, "desc") && !sps_named(c, "title") && !sps_named(c, "metadata")) return true;
    }
    return false;
}

/* §14.1.1 "Using paint servers as templates" over the `href` chain from `g`: each attribute from the first element
   that specifies it, the geometry only from elements of `g`'s own kind (the attributes each element's `href`
   copies), a negative `r` or `fr` being an error that leaves the attribute unspecified (§14.2.3.1). The chain ends at
   a reference that is not a different gradient element, or that names an element already on it. */
static void sps_collect(lxb_dom_element_t *g, SpsAttributes *a)
{
    bool radial = sps_named(g, "radialGradient");
    lxb_dom_element_t **seen = NULL;
    size_t nseen = 0, cap = 0;
    lxb_dom_element_t *cur = g;

    memset(a, 0, sizeof *a);
    while (cur != NULL) {
        char *href;
        lxb_dom_element_t *next;

        if (nseen == cap) {
            lxb_dom_element_t **v = lexbor_realloc(seen, (cap = cap ? cap * 2 : 4) * sizeof *v);

            CHECK(v != NULL, "paint: OOM following a gradient's templates");
            seen = v;
        }
        seen[nseen++] = cur;
        if (sps_named(cur, radial ? "radialGradient" : "linearGradient")) {
            for (int i = 0; i < (radial ? 6 : 4); i++) {
                if (a->geometry[i] != NULL) continue;
                a->geometry[i] = svg_attr(cur, radial ? RADIAL_ATTRS[i] : LINEAR_ATTRS[i]);
                if (a->geometry[i] != NULL && radial && (i == 2 || i == 5)) {
                    double r;

                    if (svg_length(cur, a->geometry[i], SVG_AXIS_OTHER, 1, 1, &r) && r < 0) {
                        free(a->geometry[i]);
                        a->geometry[i] = NULL;
                    }
                }
            }
        }
        if (a->units == NULL) a->units = svg_attr(cur, "gradientUnits");
        if (a->spread == NULL) a->spread = svg_attr(cur, "spreadMethod");
        if (a->transform == NULL && lxb_dom_element_attr_by_name(cur, (const lxb_char_t *)"gradientTransform", 17))
            a->transform = cur;
        if (a->stops == NULL && sps_has_content(cur)) a->stops = cur;
        href = svg_uri_reference_href(cur);
        next = href != NULL ? svg_uri_reference_target(cur, href, strlen(href), SVG_URI_TEMPLATE) : NULL;
        free(href);
        if (next != NULL && !sps_is_gradient(next)) next = NULL;
        for (size_t i = 0; next != NULL && i < nseen; i++)
            if (seen[i] == next) next = NULL;
        cur = next;
    }
    free(seen);
}

static void sps_attributes_free(SpsAttributes *a)
{
    for (int i = 0; i < 6; i++) free(a->geometry[i]);
    free(a->units);
    free(a->spread);
}

/* §14.2.4.1's `offset`, `<number> | <percentage>`, as a fraction; the initial 0 for a value in error. */
static double sps_offset(lxb_dom_element_t *stop)
{
    char *s = svg_attr(stop, "offset");
    const char *p = s;
    double v = 0;

    if (s == NULL) return 0;
    while (svg_wsp(*p)) p++;
    if (svg_number(&p, &v)) {
        if (*p == '%') {
            v /= 100.0;
            p++;
        }
        while (svg_wsp(*p)) p++;
        if (*p != '\0') v = 0;
    } else {
        v = 0;
    }
    free(s);
    return v;
}

/* §14.2.4's stop children of `holder`, at their §14.2.4.3 used offsets, with `opacity` multiplied into each alpha.
   Answers how many; `*out` is owned (NULL for none). */
static uint32_t sps_stops(lxb_dom_element_t *holder, double opacity, SvgGradientStop **out)
{
    SvgGradientStop *v = NULL;
    uint32_t n = 0, cap = 0;
    double floor_offset = 0;

    *out = NULL;
    if (holder == NULL) return 0;
    for (lxb_dom_node_t *c = lxb_dom_interface_node(holder)->first_child; c != NULL; c = c->next) {
        lxb_dom_element_t *stop;
        CssColor color;
        char *o;
        double offset, so;
        bool ok;

        if (c->type != LXB_DOM_NODE_TYPE_ELEMENT || !sps_named(lxb_dom_interface_element(c), "stop")) continue;
        stop = lxb_dom_interface_element(c);
        /* "Gradient offset values less than 0 (or less than 0%) are rounded up to 0%. Gradient offset values
           greater than 1 (or greater than 100%) are rounded down to 100%", then raised to "the largest of all
           previous offset values". */
        offset = fmin(1.0, fmax(0.0, sps_offset(stop)));
        if (offset < floor_offset) offset = floor_offset;
        floor_offset = offset;
        ok = css_used_color(stop, "stop-color", &color);
        DCHECK(ok, "a stop's used stop-color came back as none; its COLOR row computes one for every element");
        (void)ok;
        css_color_convert(&color, CSS_COLOR_SPACE_SRGB);
        o = css_computed_value(stop, "stop-opacity");
        DCHECK(o != NULL, "the computed stop-opacity came back as no value; its row has an initial value");
        so = strtod(o, NULL);
        free(o);
        /* §14.2.4.2: "the product of the value of stop-opacity and the opacity of the value of stop-color". */
        color.a = fmin(1.0, fmax(0.0, color.a)) * so * opacity;
        if (n == cap) {
            SvgGradientStop *g = lexbor_realloc(v, (cap = cap ? cap * 2 : 4) * sizeof *g);

            CHECK(g != NULL, "paint: OOM collecting a gradient's stops");
            v = g;
        }
        v[n].offset = offset;
        v[n].color = color;
        n++;
    }
    *out = v;
    return n;
}

SvgPaintServerKind svg_paint_server_resolve(lxb_dom_element_t *el, const char *url, size_t url_len,
                                            const double *bbox, double vw, double vh, double opacity,
                                            CssColor *color, SvgGradient *out)
{
    lxb_dom_element_t *server = svg_uri_reference_target(el, url, url_len, SVG_URI_PROPERTY);
    SpsAttributes a;
    SvgGradientStop *stops;
    uint32_t nstops;
    bool radial, obb;
    double m[6] = { 1, 0, 0, 1, 0, 0 }, bw = vw, bh = vh;

    DCHECK(color != NULL && out != NULL, "a paint server was resolved into nowhere");
    memset(out, 0, sizeof *out);
    /* §13.2: a reference "to an element that does not exist or which is not a valid paint server" is invalid. */
    if (server == NULL || (!sps_is_gradient(server) && !sps_named(server, "pattern")))
        return SVG_PAINT_SERVER_INVALID;
    if (sps_named(server, "pattern")) {
        DFAIL("SVG 2 §14.3's pattern paint server is not built. BUILD its tile (patternUnits, patternContentUnits, "
              "viewBox) as a display list of the pattern's content repeated under the shape");
        return SVG_PAINT_SERVER_NONE;
    }
    radial = sps_named(server, "radialGradient");
    sps_collect(server, &a);
    nstops = sps_stops(a.stops, opacity, &stops);
    /* §14.2.4.3: "If no stops are defined, then painting shall occur as if 'none' were specified as the paint
       style. If one stop is defined, then paint with the solid color fill using the color defined for that
       gradient stop." */
    if (nstops < 2) {
        if (nstops == 1) *color = stops[0].color;
        free(stops);
        sps_attributes_free(&a);
        return nstops == 1 ? SVG_PAINT_SERVER_COLOR : SVG_PAINT_SERVER_NONE;
    }
    obb = a.units == NULL || strcmp(a.units, "userSpaceOnUse") != 0;
    if (obb) {
        /* §8.11: "When the geometry of the applicable element has no width or height and objectBoundingBox is
           specified, then the given effect (e.g., a gradient or a filter) will be ignored." Chrome 155 ignores it
           as an invalid reference, painting the fallback: a horizontal line stroked `url(#g) green` with an
           objectBoundingBox gradient is green (paint9-chrome/svggrad-chrome155.png, lane scratchpad). */
        if (bbox == NULL || !(bbox[2] > bbox[0]) || !(bbox[3] > bbox[1])) {
            free(stops);
            sps_attributes_free(&a);
            return SVG_PAINT_SERVER_INVALID;
        }
        /* "[ (maxx-minx) 0 0 (maxy-miny) minx miny ]", and a percentage "represents the same value as the
           corresponding decimal value", a percentage of the unit square. */
        m[0] = bbox[2] - bbox[0];
        m[3] = bbox[3] - bbox[1];
        m[4] = bbox[0];
        m[5] = bbox[1];
        bw = bh = 1;
    }
    if (a.transform != NULL) {
        /* gradientTransform is the `transform` presentation attribute of a gradient (SVG 2 §6.6), "post-multiplied
           to (i.e., inserted to the right of)" the bounding box units' matrix. */
        /* css-transforms-1 §5: "For the SVG linearGradient and radialGradient elements, the reference box gets
           defined by the gradientUnits attribute", the unit square or the viewport. */
        const double box[4] = { 0, 0, bw, bh };
        CssTransformMatrix t = css_transform_matrix_svg_local(a.transform, box, bw, bh);
        double r[6];

        DCHECK(t.p.px == 0 && t.q.px == 0 && t.s.px == 1,
               "a gradient's transform is projective; css-transforms-2's 3D functions are not flattened here");
        r[0] = m[0] * t.a.px + m[2] * t.b.px;
        r[1] = m[1] * t.a.px + m[3] * t.b.px;
        r[2] = m[0] * t.c.px + m[2] * t.d.px;
        r[3] = m[1] * t.c.px + m[3] * t.d.px;
        r[4] = m[0] * t.e.px + m[2] * t.f.px + m[4];
        r[5] = m[1] * t.e.px + m[3] * t.f.px + m[5];
        memcpy(m, r, sizeof m);
    }
    {
        /* The initial values: §14.2.2.1's 0% 0% 100% 0%, and §14.2.3.1's 50% for cx, cy and r, fx and fy
           coinciding with cx and cy, and 0% for fr. */
        static const char *const LINEAR_INITIAL[4] = { "0%", "0%", "100%", "0%" };
        static const char *const RADIAL_INITIAL[6] = { "50%", "50%", "50%", NULL, NULL, "0%" };
        static const SvgAxis LINEAR_AXIS[4] = { SVG_AXIS_X, SVG_AXIS_Y, SVG_AXIS_X, SVG_AXIS_Y };
        static const SvgAxis RADIAL_AXIS[6] = { SVG_AXIS_X, SVG_AXIS_Y, SVG_AXIS_OTHER, SVG_AXIS_X, SVG_AXIS_Y,
                                                SVG_AXIS_OTHER };

        for (int i = 0; i < (radial ? 6 : 4); i++) {
            const char *initial = radial ? RADIAL_INITIAL[i] : LINEAR_INITIAL[i];
            SvgAxis axis = radial ? RADIAL_AXIS[i] : LINEAR_AXIS[i];

            bool ok;

            if (a.geometry[i] != NULL && svg_length(server, a.geometry[i], axis, bw, bh, &out->v[i])) continue;
            if (initial == NULL) {
                out->v[i] = out->v[i - 3];
                continue;
            }
            ok = svg_length(server, initial, axis, bw, bh, &out->v[i]);
            DCHECKF(ok, "the initial value `%s` of a gradient attribute is outside SVG 2 §8.9's grammar", initial);
            (void)ok;
        }
    }
    out->radial = radial;
    out->spread = a.spread == NULL                     ? SVG_SPREAD_PAD
                  : strcmp(a.spread, "reflect") == 0 ? SVG_SPREAD_REFLECT
                  : strcmp(a.spread, "repeat") == 0  ? SVG_SPREAD_REPEAT
                                                     : SVG_SPREAD_PAD;
    memcpy(out->m, m, sizeof m);
    out->stops = stops;
    out->nstops = nstops;
    sps_attributes_free(&a);
    /* §14.2.2.2: "If ‘x1’ = ‘x2’ and ‘y1’ = ‘y2’, then the area to be painted will be painted as a single color
       using the color and opacity of the last gradient stop." §14.2.3.2: "If the start circle fully overlaps with
       the end circle, no gradient is drawn." */
    if (!radial && out->v[0] == out->v[2] && out->v[1] == out->v[3]) {
        *color = stops[nstops - 1].color;
        svg_gradient_free(out);
        return SVG_PAINT_SERVER_COLOR;
    }
    if (radial && out->v[0] == out->v[3] && out->v[1] == out->v[4] && out->v[2] == out->v[5]) {
        svg_gradient_free(out);
        return SVG_PAINT_SERVER_NONE;
    }
    return SVG_PAINT_SERVER_GRADIENT;
}

/* §14.2's colour at gradient position `t` in [0, 1]: the stop colour before the first stop and after the last, and
   between two stops their per-channel linear interpolation; at a repeated offset "the latter gradient stop
   controls the color value". */
static CssColor sps_color_at(const SvgGradient *g, double t)
{
    uint32_t i = 0;
    const SvgGradientStop *s0, *s1;
    double f;
    CssColor c;

    while (i + 1 < g->nstops && g->stops[i + 1].offset <= t) i++;
    if (i + 1 == g->nstops || t < g->stops[0].offset) return g->stops[t < g->stops[0].offset ? 0 : i].color;
    s0 = &g->stops[i];
    s1 = &g->stops[i + 1];
    f = (t - s0->offset) / (s1->offset - s0->offset);
    c = s0->color;
    for (int k = 0; k < 3; k++) c.c[k] = s0->color.c[k] + (s1->color.c[k] - s0->color.c[k]) * f;
    c.a = s0->color.a + (s1->color.a - s0->color.a) * f;
    return c;
}

/* The weighted average of the stops (§14.2.3.1's resolution for a focal point on the end circle under `repeat`):
   the mean of the colour over one period, in the space the gradient is interpolated in. */
static CssColor sps_average(const SvgGradient *g)
{
    const SvgGradientStop *s = g->stops;
    uint32_t n = g->nstops;
    CssColor c = s[0].color;
    double w0 = s[0].offset, wn = 1.0 - s[n - 1].offset;

    for (int k = 0; k < 3; k++) c.c[k] = s[0].color.c[k] * w0 + s[n - 1].color.c[k] * wn;
    c.a = s[0].color.a * w0 + s[n - 1].color.a * wn;
    for (uint32_t i = 0; i + 1 < n; i++) {
        double w = (s[i + 1].offset - s[i].offset) / 2.0;

        for (int k = 0; k < 3; k++) c.c[k] += (s[i].color.c[k] + s[i + 1].color.c[k]) * w;
        c.a += (s[i].color.a + s[i + 1].color.a) * w;
    }
    return c;
}

/* The radial gradient's position ω at (x, y): HTML §4.12.5.1.10's createRadialGradient steps, which §14.2.3.2 aligns
   with, over the start circle (fx, fy, fr) at ω = 0 and the end circle (cx, cy, r) at ω = 1 — the largest ω whose
   circle passes through the point with a radius not below zero. False where no circle does; `*tangent` says the
   start circle touches the end circle from inside, the equation's degenerate case. */
static bool sps_radial_position(const SvgGradient *g, double x, double y, double *t, bool *tangent)
{
    double cdx = g->v[0] - g->v[3], cdy = g->v[1] - g->v[4], dr = g->v[2] - g->v[5];
    double pdx = x - g->v[3], pdy = y - g->v[4], fr = g->v[5];
    /* |p - c(ω)|² = r(ω)² as a·ω² - 2b·ω + c = 0. */
    double a = cdx * cdx + cdy * cdy - dr * dr, b = pdx * cdx + pdy * cdy + fr * dr;
    double c = pdx * pdx + pdy * pdy - fr * fr;

    *tangent = a == 0.0;
    if (a == 0.0) {
        if (b == 0.0) return false;
        *t = c / (2.0 * b);
        return fr + *t * dr >= 0.0;
    }
    {
        double disc = b * b - a * c, s, hi, lo;

        if (disc < 0.0) return false;
        s = sqrt(disc);
        hi = fmax((b + s) / a, (b - s) / a);
        lo = fmin((b + s) / a, (b - s) / a);
        if (fr + hi * dr >= 0.0) {
            *t = hi;
            return true;
        }
        if (fr + lo * dr >= 0.0) {
            *t = lo;
            return true;
        }
        return false;
    }
}

bool svg_gradient_color_at(const SvgGradient *g, double x, double y, CssColor *out)
{
    double t;

    DCHECK(g != NULL && g->nstops >= 2 && out != NULL, "a gradient colour was asked of no gradient");
    if (g->radial) {
        bool tangent;

        if (!sps_radial_position(g, x, y, &t, &tangent)) {
            /* §14.2.3.1: with the focal point on the end circle under `repeat`, "the paint should generate a
               color that is the weighted average (by offset) of all the gradient stops". */
            if (!tangent || g->spread != SVG_SPREAD_REPEAT) return false;
            *out = sps_average(g);
            return true;
        }
    } else if (g->conic) {
        t = (atan2(y - g->v[2], x - g->v[1]) - g->v[0]) / (2 * M_PI);
        t -= floor(t);
    } else {
        double dx = g->v[2] - g->v[0], dy = g->v[3] - g->v[1];

        t = ((x - g->v[0]) * dx + (y - g->v[1]) * dy) / (dx * dx + dy * dy);
    }
    switch (g->spread) {
    case SVG_SPREAD_PAD:
        t = fmin(1.0, fmax(0.0, t));
        break;
    case SVG_SPREAD_REPEAT:
        t -= floor(t);
        break;
    case SVG_SPREAD_REFLECT: {
        double k = floor(t);

        t -= k;
        if (fmod(fabs(k), 2.0) == 1.0) t = 1.0 - t;
        break;
    }
    }
    *out = sps_color_at(g, t);
    return true;
}

void svg_gradient_copy(const SvgGradient *g, SvgGradient *out)
{
    *out = *g;
    if (g->nstops == 0) return;
    out->stops = lexbor_malloc(g->nstops * sizeof *out->stops);
    CHECK(out->stops != NULL, "paint: OOM copying a gradient's stops");
    memcpy(out->stops, g->stops, g->nstops * sizeof *out->stops);
}

void svg_gradient_free(SvgGradient *g)
{
    free(g->stops);
    memset(g, 0, sizeof *g);
}
