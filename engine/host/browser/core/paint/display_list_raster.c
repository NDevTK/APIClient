/* THE INK BECOMING PIXELS. See display_list_raster.h for why the extent is an operand rather than a field on
   a list, why a canvas mark's own rectangle is read by nothing here, why a rectangle goes through the path
   road rather than through a scanline loop of this file's own, and what the border mark is waiting on. */
#include <math.h>
#include <stddef.h>
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "core/css/css_color.h"
#include "core/css/css_length.h"
#include "core/graphics/filter_effect.h"
#include "core/css/font_metrics.h"   /* the face each glyph mark names, the one its advance was measured in */
#include "core/graphics/raster_path.h"
#include "core/graphics/raster_stroke.h"
#include "core/graphics/raster_surface.h"
#include "core/graphics/rasterizer.h"
#include "core/paint/display_list.h"
#include "core/paint/display_list_places.h"
#include "core/paint/display_list_raster.h"
#include "core/graphics/filter_surface.h"
#include "core/graphics/raster_warp.h"

void display_list_raster_region_size(const DisplayPx region[4], double device_px_per_css_px,
                                     int *width, int *height)
{
    double w, h;

    DCHECK(region != NULL && width != NULL && height != NULL,
           "CSS 2.1 §2.3.1 \"The canvas\"'s region was converted to device pixels through a null");
    /* BOTH OPERANDS ARE THIS ENGINE'S OWN ARITHMETIC AND NEITHER IS A PAGE'S NUMBER, which is the line
       CLAUDE.md draws for what a DCHECK may stand on. The region is core/frame/viewport.h's initial
       containing block and the ratio is its `devicePixelRatio`; a page can declare neither. */
    DCHECKF(isfinite(region[2].px) && region[2].px >= 0.0 && isfinite(region[3].px) && region[3].px >= 0.0,
            "CSS 2.1 §2.3.1's rendered region is %g x %g CSS pixels — an extent is a distance between "
            "parallel edges and cannot be negative, and a non-finite one is a derivation that lost an "
            "operand rather than a size any medium established", region[2].px, region[3].px);
    DCHECKF(isfinite(device_px_per_css_px) && device_px_per_css_px > 0.0,
            "a surface was sized at %g device pixels per CSS pixel — CSSOM VIEW §4 \"Extensions to the Window "
            "Interface\"' `devicePixelRatio` is a ratio of two lengths, so a zero or a negative is "
            "core/frame/viewport.h's answer having gone wrong and never a number a document stated",
            device_px_per_css_px);
    w = ceil(region[2].px * device_px_per_css_px);
    h = ceil(region[3].px * device_px_per_css_px);
    /* A `CHECK` AND NOT A `DCHECK`, because the two casts below run in RELEASE as well as in dev and a
       double outside the range of an int converts with UNDEFINED BEHAVIOUR. A guard compiled out leaves that
       conversion with nothing in front of it, which is CLAUDE.md's data integrity. */
    CHECKF(w >= 0.0 && w <= 2147483647.0 && h >= 0.0 && h <= 2147483647.0,
           "a surface of %g x %g device pixels cannot be named by the dimensions a raster surface carries",
           w, h);
    *width = (int)w;
    *height = (int)h;
}

/* ONE FILL — a path this file has already built, a colour, and the two counters. It is an entry rather than
   inline code because a border mark lays up to eight of them (two per groove or ridge side) where a fill mark
   lays one, and the flatten, the
   sink and the two-counter identity are the same three statements at every one. Two spellings of them would
   be two answers to one question, which is the argument core/graphics/rasterizer.h makes about its own fill
   rules and the same reason this component has no scanline loop.
   A PATH AND AN EDGE LIST PER FILL, FRESH. `raster_path_flatten` APPENDS to its output, so a shared edge list
   would fill each shape with every shape before it. */
static void dlr_fill(const RasterPath *p, const CssColor *color, RasterSurface *surface,
                     DisplayListRasterCount *count)
{
    RasterEdges e;
    RasterPaint paint;
    size_t nspans;

    /* THE COLOUR IS READ WITHOUT ASKING THE CASCADE ANYTHING. core/paint/display_list.h's append asserts that
       every mark's colour has already been through CSS Color 4 §11 "Converting Colors" into sRGB — and it
       asks that over a SWITCH, so a border mark's FOUR side colours are each held to it and its unused
       `color` field is not; the CLAMP and the 8-bit quantization are core/graphics/raster_surface.h's, which
       that same header says. */
    DCHECKF(color->space == CSS_COLOR_SPACE_SRGB,
            "a mark's colour reached the rasterizer in colour space %d rather than in sRGB, which "
            "core/paint/display_list.c asserts at the one door ink enters a list by", (int)color->space);
    raster_edges_init(&e);
    raster_path_flatten(p, RASTER_FLATTEN_TOLERANCE_PX, &e);
    raster_paint_init(&paint, surface, color->c[0], color->c[1], color->c[2], color->a);
    /* THE REGION HANDED TO THE FILL IS THE SURFACE'S OWN, which is what makes core/graphics/raster_surface.c's
       bounds `CHECK` on every span an identity rather than a hope: the fill discards what falls outside the
       region it was given, so a region larger than the surface would be a run composited past the end of the
       allocation. */
    nspans = raster_fill(&e, RASTER_FILL_NONZERO, surface->x, surface->y, surface->width, surface->height,
                         raster_paint_span, &paint);
    /* TWO COUNTERS IN TWO COMPONENTS, HELD TO EACH OTHER. core/graphics/raster_surface.h states why the sink
       keeps its own: "a fill that emitted runs nobody received and a fill that emitted none are the same
       number at the caller, and two counts that must agree are not". Both are this codebase's own arithmetic,
       so a disagreement is a run that was reported to nobody. */
    DCHECKF(nspans == paint.spans,
            "a fill emitted %zu runs and the surface received %zu", nspans, paint.spans);
    raster_edges_free(&e);
    count->spans += paint.spans;
    count->pixels += paint.pixels;
}

/* css-backgrounds-3 §4.2 "Corner Shaping"'s edges in device pixels: a box and its four corners' radii, in
   top-left, top-right, bottom-right, bottom-left order, each horizontal then vertical. */
typedef struct {
    double x0, y0, x1, y1;
    double r[4][2];
} DlrRRect;

static bool dlr_rrect_is_square(const DlrRRect *b)
{
    for (int c = 0; c < 4; c++)
        if (b->r[c][0] != 0.0 || b->r[c][1] != 0.0) return false;
    return true;
}

/* §4.5 "Overlapping Curves"' reduction, f = min(Li/Si), applied to an edge this file derived. The outer edge
   arrives fitted; an inner edge whose sides shrank by unequal border widths may not be. */
static void dlr_rrect_fit(DlrRRect *b)
{
    static const int SIDE[4][2] = { { 0, 1 }, { 1, 2 }, { 2, 3 }, { 3, 0 } };
    double f = 1.0;

    for (int i = 0; i < 4; i++) {
        int axis = (i == 0 || i == 2) ? 0 : 1;
        double l = axis == 0 ? b->x1 - b->x0 : b->y1 - b->y0;
        double sum = b->r[SIDE[i][0]][axis] + b->r[SIDE[i][1]][axis];

        if (sum > 0.0 && l / sum < f) f = l / sum;
    }
    if (f < 1.0)
        for (int c = 0; c < 4; c++) {
            b->r[c][0] *= f;
            b->r[c][1] *= f;
        }
}

/* The edge `t` of the way from the border edge to the padding edge, `w` being the four border widths (top,
   right, bottom, left): t = 1 is §4.2's padding edge, whose radius is "the outer border radius minus the
   corresponding border thickness ... if this results in a negative value, the inner radius is zero". A corner
   left with one zero radius is square, as §4.1 says of a declared one. */
static DlrRRect dlr_rrect_inset(const DlrRRect *o, const double w[4], double t)
{
    DlrRRect b = *o;
    double dt = w[0] * t, dr = w[1] * t, db = w[2] * t, dl = w[3] * t;
    const double d[4][2] = { { dl, dt }, { dr, dt }, { dr, db }, { dl, db } };

    b.x0 += dl;
    b.y0 += dt;
    b.x1 -= dr;
    b.y1 -= db;
    for (int c = 0; c < 4; c++) {
        b.r[c][0] = fmax(0.0, o->r[c][0] - d[c][0]);
        b.r[c][1] = fmax(0.0, o->r[c][1] - d[c][1]);
        if (b.r[c][0] == 0.0 || b.r[c][1] == 0.0) b.r[c][0] = b.r[c][1] = 0.0;
    }
    dlr_rrect_fit(&b);
    return b;
}

/* A quarter ellipse as one cubic Bézier, whose control points sit 4(√2−1)/3 of each radius from the ends: the
   approximation Skia's and Blink's rounded rectangles draw, within 0.03% of the radius of the true curve. It
   reaches no `cos` or `sin`, so the vertices stay a function of IEEE arithmetic alone. */
#define DLR_KAPPA 0.5522847498307936

/* One clockwise subpath of `b`'s edge (in device space, whose y axis points down), from the top-left corner's
   end along the top. */
static void dlr_rrect_contour(RasterPath *p, const DlrRRect *b)
{
    const double (*r)[2] = b->r;
    const double k = 1.0 - DLR_KAPPA;

    raster_path_move_to(p, b->x0 + r[0][0], b->y0);
    raster_path_line_to(p, b->x1 - r[1][0], b->y0);
    if (r[1][0] > 0.0)
        raster_path_bezier_curve_to(p, b->x1 - r[1][0] * k, b->y0, b->x1, b->y0 + r[1][1] * k, b->x1,
                                    b->y0 + r[1][1]);
    raster_path_line_to(p, b->x1, b->y1 - r[2][1]);
    if (r[2][0] > 0.0)
        raster_path_bezier_curve_to(p, b->x1, b->y1 - r[2][1] * k, b->x1 - r[2][0] * k, b->y1,
                                    b->x1 - r[2][0], b->y1);
    raster_path_line_to(p, b->x0 + r[3][0], b->y1);
    if (r[3][0] > 0.0)
        raster_path_bezier_curve_to(p, b->x0 + r[3][0] * k, b->y1, b->x0, b->y1 - r[3][1] * k, b->x0,
                                    b->y1 - r[3][1]);
    raster_path_line_to(p, b->x0, b->y0 + r[0][1]);
    if (r[0][0] > 0.0)
        raster_path_bezier_curve_to(p, b->x0, b->y0 + r[0][1] * k, b->x0 + r[0][0] * k, b->y0,
                                    b->x0 + r[0][0], b->y0);
    raster_path_close_path(p);
}

/* A closed polygon's vertices, owned. */
typedef struct {
    double (*v)[2];
    size_t n, cap;
} DlrPoly;

static void dlr_poly_push(DlrPoly *poly, double x, double y)
{
    if (poly->n == poly->cap) {
        poly->cap = poly->cap ? poly->cap * 2 : 64;
        poly->v = realloc(poly->v, poly->cap * sizeof *poly->v);
        CHECK(poly->v != NULL, "out of memory growing a border contour's vertices");
    }
    poly->v[poly->n][0] = x;
    poly->v[poly->n][1] = y;
    poly->n++;
}

/* `b`'s edge flattened by the one flattener every fill uses, as vertices; reversed for an inner contour, whose
   winding then cancels the outer one's under the nonzero rule. */
static void dlr_poly_of_rrect(const DlrRRect *b, bool reverse, DlrPoly *out)
{
    RasterPath p;
    RasterEdges e;

    raster_path_init(&p);
    dlr_rrect_contour(&p, b);
    raster_edges_init(&e);
    raster_path_flatten(&p, RASTER_FLATTEN_TOLERANCE_PX, &e);
    out->n = 0;
    for (size_t i = 0; i < e.n; i++) {
        DCHECK(i == 0 || (e.v[i].x0 == e.v[i - 1].x1 && e.v[i].y0 == e.v[i - 1].y1),
               "a flattened rounded edge is not one chain, which raster_path_flatten makes of one subpath");
        dlr_poly_push(out, e.v[reverse ? e.n - 1 - i : i].x0, e.v[reverse ? e.n - 1 - i : i].y0);
    }
    raster_edges_free(&e);
    raster_path_free(&p);
}

/* Sutherland–Hodgman: `in` clipped to the convex polygon `clip` of `k` vertices, into `out`. Clipping each
   contour of a nonzero-filled shape to one convex region keeps every winding number inside the region, so the
   clipped contours fill the shape's intersection with it. */
static void dlr_poly_clip(const DlrPoly *in, const double (*clip)[2], int k, DlrPoly *out)
{
    DlrPoly a = { 0 }, b = { 0 };
    double area = 0.0;

    for (int j = 0; j < k; j++)
        area += clip[j][0] * clip[(j + 1) % k][1] - clip[(j + 1) % k][0] * clip[j][1];
    out->n = 0;
    if (area == 0.0) return;
    for (size_t i = 0; i < in->n; i++) dlr_poly_push(&a, in->v[i][0], in->v[i][1]);
    for (int j = 0; j < k && a.n > 0; j++) {
        const double *c0 = clip[j], *c1 = clip[(j + 1) % k];
        double ex = c1[0] - c0[0], ey = c1[1] - c0[1];

        b.n = 0;
        for (size_t i = 0; i < a.n; i++) {
            const double *p = a.v[i], *q = a.v[(i + 1) % a.n];
            double sp = (ex * (p[1] - c0[1]) - ey * (p[0] - c0[0])) * area;
            double sq = (ex * (q[1] - c0[1]) - ey * (q[0] - c0[0])) * area;

            if (sp >= 0.0) dlr_poly_push(&b, p[0], p[1]);
            if ((sp >= 0.0) != (sq >= 0.0)) {
                double u = sp / (sp - sq);

                dlr_poly_push(&b, p[0] + (q[0] - p[0]) * u, p[1] + (q[1] - p[1]) * u);
            }
        }
        DlrPoly t = a;
        a = b;
        b = t;
    }
    for (size_t i = 0; i < a.n; i++) dlr_poly_push(out, a.v[i][0], a.v[i][1]);
    free(a.v);
    free(b.v);
}

static void dlr_poly_append(RasterPath *p, const DlrPoly *poly)
{
    if (poly->n < 3) return;
    raster_path_move_to(p, poly->v[0][0], poly->v[0][1]);
    for (size_t i = 1; i < poly->n; i++) raster_path_line_to(p, poly->v[i][0], poly->v[i][1]);
    raster_path_close_path(p);
}

/* ONE AXIS-ALIGNED RECTANGLE, through the path road for display_list_raster.h's own reason: a rectangle whose
   edges do not land on pixel boundaries has FRACTIONAL COVERAGE at every edge pixel, and a coverage written
   here would be a second answer to the question core/graphics/rasterizer.c already answers analytically. */
static void dlr_fill_rect(double x, double y, double w, double h, const CssColor *color,
                          RasterSurface *surface, DisplayListRasterCount *count)
{
    RasterPath p;

    raster_path_init(&p);
    raster_path_rect(&p, x, y, w, h);
    dlr_fill(&p, color, surface, count);
    raster_path_free(&p);
}

/* A box's two edges along an axis, at the device pixels nearest them (Blink's ToPixelSnappedRect): each edge is rounded on
   its own, so boxes that touch still do, and an extent past 1/16 of a pixel keeps at least one. */
static void dlr_snap_edges(double *lo, double *hi)
{
    double extent = *hi - *lo;

    *lo = floor(*lo + 0.5);
    *hi = floor(*hi + 0.5);
    if (*hi == *lo && extent > 4.0 / 64.0) *hi += 1.0;
}

/* A FILL_RECT mark's area at `s` device pixels per CSS pixel, clipped to its corners' curves when it has any
   (css-backgrounds-3 §4.3 "Corner Clipping"). */
static DlrRRect dlr_mark_rrect(const DisplayMark *m, double s)
{
    DlrRRect b;

    b.x0 = m->rect[0].px * s;
    b.y0 = m->rect[1].px * s;
    b.x1 = b.x0 + m->rect[2].px * s;
    b.y1 = b.y0 + m->rect[3].px * s;
    if (m->whole_px && m->kind != DISPLAY_MARK_SHADOW) {    /* a shadow's shape is not a box (dlr_shadow) */
        dlr_snap_edges(&b.x0, &b.x1);
        dlr_snap_edges(&b.y0, &b.y1);
    }
    for (int c = 0; c < 4; c++) {
        b.r[c][0] = m->radii[c][0].px * s;
        b.r[c][1] = m->radii[c][1].px * s;
    }
    return b;
}

static void dlr_fill_mark(const DisplayMark *m, double s, RasterSurface *surface, DisplayListRasterCount *count)
{
    DlrRRect b = dlr_mark_rrect(m, s);
    RasterPath p;

    if (dlr_rrect_is_square(&b)) {
        dlr_fill_rect(b.x0, b.y0, b.x1 - b.x0, b.y1 - b.y0, &m->color, surface, count);
        return;
    }
    raster_path_init(&p);
    dlr_rrect_contour(&p, &b);
    dlr_fill(&p, &m->color, surface, count);
    raster_path_free(&p);
}

/* ONE CONVEX QUADRILATERAL, its four vertices in order — MOVE, three LINEs and a CLOSE, which is exactly
   `raster_path_rect`'s own spelling one shape over and reaches neither `cos`, `sin` nor `hypot`.
   THAT IS NOT AN INCIDENTAL PROPERTY AND IS THE REASON A SIDE IS A QUADRILATERAL RATHER THAN AN OUTLINE.
   core/graphics/raster_path.c's residual narrows the byte-for-byte agreement of two HOSTS to paths with no
   `CANVAS_PATH_OP_ARC` in them, because a vertex off `cos` and `sin` is a function of the platform's math
   library; those calls sit in `rp_flatten_arc`, `rp_quad_segments` and `rp_bezier_segments` and a MOVE, a
   LINE and a CLOSE reach `rp_emit` alone. So a border drawn this way keeps core/graphics/rasterizer.h's
   cross-host checksum oracle intact, and the first style that needs a curve is the first that does not. */
static void dlr_quad(RasterPath *p, const double q[4][2])
{
    raster_path_move_to(p, q[0][0], q[0][1]);
    raster_path_line_to(p, q[1][0], q[1][1]);
    raster_path_line_to(p, q[2][0], q[2][1]);
    raster_path_line_to(p, q[3][0], q[3][1]);
    raster_path_close_path(p);
}

/* THE SHOELACE AREA OF ONE QUADRILATERAL, unsigned. This exists for the assert in `dlr_border` and for
   nothing else: it reads the VERTICES that are about to be handed to the path, so the number it answers is a
   function of the coordinates the fill will actually see rather than of the extents they were built from. */
static double dlr_quad_area(const double q[4][2])
{
    double twice = 0.0;
    int k;

    for (k = 0; k < 4; k++) {
        const double *a = q[k], *b = q[(k + 1) & 3];
        twice += a[0] * b[1] - b[0] * a[1];
    }
    return fabs(twice) * 0.5;
}

/* WHAT THE FOUR WEDGES COVER, LESS CSS 2.1 §8.1 "Box dimensions"' BORDER AREA — positive when something is
   covered twice and negative when something is covered by nothing.
   IT IS CALLED FROM THE DCHECK IN `dlr_border` AND FROM NOWHERE ELSE, which is core/paint/display_list.c's
   own idiom for a predicate an assert owns and is why the four shoelaces cost a release build nothing: a
   `DCHECKF`'s condition is `((void)sizeof(cond))` there and its message arguments go through
   `APICLIENT_FMT_UNUSED`, which is a `sizeof` too, so neither is evaluated. `clang -Wall -DAPICLIENT_DEV=0`
   therefore reports this as not needed and not emitted; a reader meeting that has found the assert compiled
   out and not a dead predicate, and the answer is neither to drop it nor to call it outside the DCHECK. */
static double dlr_wedge_surplus(const double q[4][4][2], double w, double h,
                                double t, double r, double b, double l)
{
    double wedges = 0.0;
    int i;

    for (i = 0; i < 4; i++) wedges += dlr_quad_area(q[i]);
    return wedges - (w * h - (w - l - r) * (h - t - b));
}

/* THE FOUR MITRED WEDGES OF ONE BORDER MARK, in device pixels, indexed top, right, bottom, left — which is
 * core/paint/display_list.h's own order for `side` and `used_value_border_widths_px`' order for the widths it
 * came from, so the index cannot come apart from the derivation by a rotation.
 *
 * EACH SIDE IS A TRAPEZOID AND NOT A RECTANGLE, WHICH IS THE WHOLE OF WHAT THIS GEOMETRY DECIDES. Four side
 * RECTANGLES overlap in a square at every corner, so a box with two border colours would come out with one
 * painted over the other in a square whose winner is whichever loop ran last — WRONG ink rather than narrow
 * ink. A wedge runs from a side's own outer edge to the padding edge and meets its two neighbours on the
 * DIAGONAL through the padding-edge corner, which partitions the border area with no overlap and no gap.
 *
 * THE MITRE IS A CONFORMING CHOICE AND THE STANDARD SAYS SO IN AS MANY WORDS. css-backgrounds-3 §3.2 "Line
 * Patterns: the border-style properties" ends with "Note: This specification does not define how borders of
 * different styles should be joined in the corner", which is the note that governs a SQUARE corner and is
 * therefore this component's; css-backgrounds-3 §4.4 "Color and Style Transitions" is one level down inside
 * §4 "Rounded Corners" and constrains the region for a corner that has radii — "Color and style transitions
 * must be contained within the segment of the border that intersects the smallest rectangle that contains
 * both border radii as well as the center of the inner curve (which may be a point representing the corner
 * of the padding edge, if the border radii are smaller than the border width)" — and then leaves the shape:
 * "However it is not defined what these transitions look like or what function maps from this ratio to a
 * point on the curve". At a zero radius that smallest rectangle IS the corner square between the border-box
 * corner and the padding-edge corner, and the diagonal lies inside it, so the mitre satisfies §4.4's MUST as
 * well. §3.2's note is cited first because it is the one that reaches a corner with no radius at all.
 *
 * THE PICK IS LOAD-BEARING FOR THE COMPONENT AND NOT FOR ONE STYLE, which is what separates it from the
 * per-style splits below: without SOME partition of the corner there is no way to draw any border at all,
 * so this choice is forced by the problem, where a `double` line's thickness is a second choice a side
 * that is ALREADY DRAWABLE needs. That is why the two are stated differently and not merely in different
 * places — this one is argued from the problem, and the third `DLR_DOUBLE_LINE_NUM` picks is named as
 * this USER AGENT'S beside the two sections that decline to state it. */
typedef struct { double x0, y0, x1, y1, xi0, yi0, xi1, yi1; } DlrBorderEdges;

static void dlr_border_wedges(const DlrBorderEdges *b, double q[4][4][2])
{
    /* top */
    q[0][0][0] = b->x0;  q[0][0][1] = b->y0;
    q[0][1][0] = b->x1;  q[0][1][1] = b->y0;
    q[0][2][0] = b->xi1; q[0][2][1] = b->yi0;
    q[0][3][0] = b->xi0; q[0][3][1] = b->yi0;
    /* right */
    q[1][0][0] = b->x1;  q[1][0][1] = b->y0;
    q[1][1][0] = b->x1;  q[1][1][1] = b->y1;
    q[1][2][0] = b->xi1; q[1][2][1] = b->yi1;
    q[1][3][0] = b->xi1; q[1][3][1] = b->yi0;
    /* bottom */
    q[2][0][0] = b->x1;  q[2][0][1] = b->y1;
    q[2][1][0] = b->x0;  q[2][1][1] = b->y1;
    q[2][2][0] = b->xi0; q[2][2][1] = b->yi1;
    q[2][3][0] = b->xi1; q[2][3][1] = b->yi1;
    /* left */
    q[3][0][0] = b->x0;  q[3][0][1] = b->y1;
    q[3][1][0] = b->x0;  q[3][1][1] = b->y0;
    q[3][2][0] = b->xi0; q[3][2][1] = b->yi0;
    q[3][3][0] = b->xi0; q[3][3][1] = b->yi1;
}

/* THIS USER AGENT'S `double` SPLIT, AS A RATIO OF INTEGERS SO ITS ONE CONSTRAINT IS A COMPILE-TIME ONE.
 * NO SECTION STATES THE THICKNESS AND BOTH STATE THE SUM. CSS 2.1 §8.5.3 "Border style: 'border-top-style',
 * 'border-right-style', 'border-bottom-style', 'border-left-style', and 'border-style'" gives `double` as
 * "The border is two solid lines. The sum of the two lines and the space between them equals the value of
 * 'border-width'", and css-backgrounds-3 §3.2 "Line Patterns: the border-style properties" renders it as
 * "two parallel solid lines with some space between them" and then says the rest outright in its own
 * parenthesis — "The thickness of the lines is not specified, but the sum of the lines and the space must
 * equal border-width." So the THICKNESS is this user agent's pick and the SUM is the standards', which is
 * why the pick is a FRACTION OF THE USED WIDTH rather than a length: at any width the two lines and the
 * space are NUM/DEN, (DEN-2*NUM)/DEN and NUM/DEN of it and add to exactly DEN/DEN, so the sentence both
 * sections state holds by construction at every width rather than at the one this file was written against.
 * A THIRD IS THE PICK. What the two sections constrain is only that the space not be negative, and that is
 * the `_Static_assert` below — an INTEGER one, which is why the fraction is spelled as a ratio rather than
 * as a `double`: a floating comparison is not an integer constant expression, so it would have to become a
 * runtime check of a literal against a literal, which is the shape CLAUDE.md names as an assert whose two
 * sides cannot disagree. */
#define DLR_DOUBLE_LINE_NUM 1
#define DLR_DOUBLE_LINE_DEN 3
_Static_assert(DLR_DOUBLE_LINE_NUM > 0 && 2 * DLR_DOUBLE_LINE_NUM <= DLR_DOUBLE_LINE_DEN,
               "this user agent's `double` split lays a line of NUM/DEN of the used width at each edge of a "
               "side, so a NUM of zero draws no line at all and a 2*NUM past DEN overlaps the two lines in "
               "the middle. css-backgrounds-3 §3.2's \"the sum of the lines and the space must equal "
               "border-width\" is the sum this ratio satisfies by construction; a NEGATIVE space is the one "
               "way to spell a ratio that does not, and it is the only thing either section forbids");

/* ONE SUB-BAND OF ONE MITRED WEDGE, at depths `a` and `b` of the way from the side's OUTER edge to the
 * padding edge — [0, 1] being the whole wedge and giving its own four vertices back unchanged.
 * IT INTERPOLATES THE TWO MITRE DIAGONALS AND NOT THE TWO PARALLEL EDGES, which is the only construction
 * that stays inside the wedge. `dlr_border_wedges` indexes a wedge outer-first, outer-second, inner-second,
 * inner-first, so q[0]->q[3] and q[1]->q[2] ARE that side's two diagonals and the point at depth t on each
 * is the band's own corner there; the band therefore narrows exactly as the wedge does. A band built
 * instead by insetting the outer edge along its own normal keeps the outer edge's LENGTH, so it leaves the
 * wedge at both ends and paints into the two neighbouring sides — which is the overlap the wedges exist to
 * remove, re-introduced one level down.
 * IT REACHES NO `cos`, `sin` OR `hypot`: every coordinate is one `-`, one `*` and one `+` over vertices
 * `dlr_border_wedges` has already produced, so display_list_raster.h's argument that this road keeps
 * core/graphics/rasterizer.h's cross-host checksum oracle intact survives a `double` side unchanged. */
static void dlr_border_subwedge(const double q[4][2], double a, double b, double out[4][2])
{
    int k;

    for (k = 0; k < 2; k++) {
        out[0][k] = q[0][k] + (q[3][k] - q[0][k]) * a;
        out[1][k] = q[1][k] + (q[2][k] - q[1][k]) * a;
        out[2][k] = q[1][k] + (q[2][k] - q[1][k]) * b;
        out[3][k] = q[0][k] + (q[3][k] - q[0][k]) * b;
    }
}

/* WHAT THREE BANDS OF ONE SIDE COVER, LESS THE WEDGE THEY WERE CUT FROM — positive when something is
   covered twice and negative when something is covered by nothing. It is `dlr_wedge_surplus` one level
   down and is called from the DCHECK in `dlr_border_side` and from nowhere else, for that predicate's own
   stated reason: a `DCHECKF`'s condition and message arguments are both a `sizeof` in release, so neither
   this nor the four shoelaces under it costs a release build anything. */
static double dlr_band_surplus(const double band[3][4][2], const double whole[4][2])
{
    return dlr_quad_area(band[0]) + dlr_quad_area(band[1]) + dlr_quad_area(band[2]) - dlr_quad_area(whole);
}

/* ONE SIDE'S INK, WHICH IS ITS STYLE'S QUESTION AND NOT ITS WIDTH'S. CSS 2.1 §8.5.3 "Border style:
 * 'border-top-style', 'border-right-style', 'border-bottom-style', 'border-left-style', and 'border-style'"
 * and css-backgrounds-3 §3.2 "Line Patterns: the border-style properties" define the same ten values, and
 * exactly ONE of them is a single filled band: CSS 2.1 §8.5.3's `solid`, "The border is a single line segment", which
 * §3.2 renders as "A single line segment". Every other value that paints draws something else, so an arm that
 * filled every non-`none` side solid would paint a `dotted` rule as a `solid` one.
 *
 * A ZERO-WIDTH SIDE RETURNS BEFORE THE STYLE IS READ, and that is the algorithm's own precondition rather
 * than a selector: a band of zero extent covers no pixel whatever is drawn in it, which is the same rule
 * core/paint/box_paint.c applies to a box whose four used widths are all zero. It is also what keeps the
 * refusals below from crashing on ink nobody asked for — a `border-style: dotted; border-width: 0` computes
 * to a used width of zero, which core/layout/used_value.c states at its own site ("0 for a `none`/`hidden`
 * style, 1/3/5px for the three keywords, the absolutized length otherwise").
 *
 * A TRANSPARENT SIDE IS STILL FILLED, deliberately and for core/paint/box_paint.c's own stated reason: an
 * alpha of zero does not settle whether a side paints, so this component composites it and lets the count
 * report the work. There is no alpha test here, which is what keeps `pixels` a function of the GEOMETRY and
 * not of the colour. */
/* css-backgrounds-3 §3.2 "Line Patterns: the border-style properties"' 3-D styles — `inset` "Looks as if the
   content on the inside of the border is sunken into the canvas", `groove` "Looks as if it were carved in the
   canvas. (This is typically achieved by creating a "shadow" from two colors that are slightly lighter and
   darker than the specified border-color.)" — as Blink's BoxBorderPainter draws them at 159.0.8154.112.
   DarkenBoxSide: an inset's top and left, and an outset's bottom and right, take the darker tone. */
static bool dlr_side_darkens(int side, DisplayBorderStyle style)
{
    DCHECK(style == DISPLAY_BORDER_STYLE_INSET || style == DISPLAY_BORDER_STYLE_OUTSET,
           "a side's tone was asked for a style other than inset or outset");
    return (side == 0 || side == 3) == (style == DISPLAY_BORDER_STYLE_INSET);
}

static float dlr_linearize(float c)
{
    return c <= 0.04045f ? c / 12.92f : powf((c + 0.055f) / 1.055f, 2.4f);
}

/* CalculateInsetOutsetColor's arm under TableDefaultBorderColorCurrentColor (stable at 155): a colour at or
   below rgb(32, 32, 32)'s relative luminance lightens once for the dark edge and twice for the light one;
   otherwise the dark edge is Color::Dark and the light edge the colour itself above rgb(235, 235, 235)'s
   luminance, else Color::Light. The luminance is ui/gfx's GetRelativeLuminance4f, in float as there. */
static CssColor dlr_inset_outset_tone(bool darken, CssColor color)
{
    CssColor srgb = color;
    float lum;

    css_color_convert(&srgb, CSS_COLOR_SPACE_SRGB);
    lum = 0.2126f * dlr_linearize((float)srgb.c[0]) + 0.7152f * dlr_linearize((float)srgb.c[1]) +
          0.0722f * dlr_linearize((float)srgb.c[2]);
    if (lum <= 0.014443844f) return darken ? css_color_light(color) : css_color_light(css_color_light(color));
    if (darken) return css_color_dark(color);
    return lum > 0.83077f ? color : css_color_light(color);
}

/* The bands one side lays and each band's colour, as fractions from the border edge (0) to the padding edge
   (1): `solid` one band, `double` the outer and inner lines, `inset`/`outset` one band in its tone, and
   DrawRidgeOrGrooveBoxSide's two: the outer half an inset (groove) or outset (ridge) and the inner half the
   other. Blink splits the snapped width W at (W + 1) / 2 from the top or left edge's outside and from the
   bottom or right edge's inside. Zero for a style this rasterizer refuses, which dlr_border_side names. */
static int dlr_side_bands(const DisplayBorderSide *side, int i, double s, double bands[2][2], CssColor tone[2])
{
    double f = (double)DLR_DOUBLE_LINE_NUM / (double)DLR_DOUBLE_LINE_DEN;
    long w = lround(side->width.px * s), outer;
    DisplayBorderStyle s1, s2;

    tone[0] = side->color;
    tone[1] = side->color;
    switch (side->style) {
    case DISPLAY_BORDER_STYLE_SOLID:
        bands[0][0] = 0.0; bands[0][1] = 1.0;
        return 1;
    case DISPLAY_BORDER_STYLE_DOUBLE:
        bands[0][0] = 0.0;     bands[0][1] = f;
        bands[1][0] = 1.0 - f; bands[1][1] = 1.0;
        return 2;
    case DISPLAY_BORDER_STYLE_INSET:
    case DISPLAY_BORDER_STYLE_OUTSET:
        bands[0][0] = 0.0; bands[0][1] = 1.0;
        tone[0] = dlr_inset_outset_tone(dlr_side_darkens(i, side->style), side->color);
        return 1;
    case DISPLAY_BORDER_STYLE_GROOVE:
    case DISPLAY_BORDER_STYLE_RIDGE:
        s1 = side->style == DISPLAY_BORDER_STYLE_GROOVE ? DISPLAY_BORDER_STYLE_INSET : DISPLAY_BORDER_STYLE_OUTSET;
        s2 = s1 == DISPLAY_BORDER_STYLE_INSET ? DISPLAY_BORDER_STYLE_OUTSET : DISPLAY_BORDER_STYLE_INSET;
        outer = (i == 0 || i == 3) ? (w + 1) / 2 : w / 2;
        f = w > 0 ? (double)outer / (double)w : 0.5;
        bands[0][0] = 0.0; bands[0][1] = f;
        bands[1][0] = f;   bands[1][1] = 1.0;
        tone[0] = dlr_inset_outset_tone(dlr_side_darkens(i, s1), side->color);
        tone[1] = dlr_inset_outset_tone(dlr_side_darkens(i, s2), side->color);
        return 2;
    case DISPLAY_BORDER_STYLE_NONE:
    case DISPLAY_BORDER_STYLE_HIDDEN:
    case DISPLAY_BORDER_STYLE_DOTTED:
    case DISPLAY_BORDER_STYLE_DASHED:
        return 0;
    }
    return 0;
}

static void dlr_border_side(const DisplayBorderSide *side, int i, double s, const double q[4][2],
                            RasterSurface *surface, DisplayListRasterCount *count)
{
    RasterPath p;
    /* THE THREE BANDS A `double` SIDE IS CUT INTO, outer line, space, inner line — declared here rather than
       in the arm so that this entry stays one translation unit's worth of C89-shaped declarations like every
       other function in this file, and read by that arm alone. */
    double band[3][4][2];
    double f;

    if (side->width.px == 0.0) return;
    switch (side->style) {
    /* CSS 2.1 §8.5.3's `none` — "No border; the computed border width is zero" — and its `hidden`, "Same as
       'none', except in terms of border conflict resolution for table elements". Both paint nothing and the
       early return above has already taken them, since both compute to a used width of zero; they are named
       here so that the day one of them stops doing so this arm says what it draws. */
    case DISPLAY_BORDER_STYLE_NONE:
    case DISPLAY_BORDER_STYLE_HIDDEN:
        return;
    /* CSS 2.1 §8.5.3's `solid`, "The border is a single line segment" — the whole wedge, and the only one of
       the ten that is a SINGLE filled band. */
    case DISPLAY_BORDER_STYLE_SOLID:
        raster_path_init(&p);
        dlr_quad(&p, q);
        dlr_fill(&p, &side->color, surface, count);
        raster_path_free(&p);
        return;
    /* CSS 2.1 §8.5.3's `double`, "The border is two solid lines" — the wedge's outer and inner thirds, with
       `DLR_DOUBLE_LINE_NUM`/`DLR_DOUBLE_LINE_DEN` above carrying this user agent's pick of the third and the
       two citations that leave it to one.
       TWO BANDS IN ONE PATH AND ONE FILL, WHICH IS WHAT KEEPS `dlr_fill`'s OWN ACCOUNT TRUE: that entry says
       a border mark lays one fill per band colour, and a second fill here would composite any pixel the two bands shared TWICE — at an alpha below one that is a visibly darker
       run, and it is the same double-composite the mitre exists to remove one level up. The two bands are
       disjoint and wound the same way, so `RASTER_FILL_NONZERO` fills both from one path and a row crossing
       both is two runs of ONE fill rather than one run of each of two. */
    case DISPLAY_BORDER_STYLE_DOUBLE:
        f = (double)DLR_DOUBLE_LINE_NUM / (double)DLR_DOUBLE_LINE_DEN;
        dlr_border_subwedge(q, 0.0, f, band[0]);
        dlr_border_subwedge(q, f, 1.0 - f, band[1]);
        dlr_border_subwedge(q, 1.0 - f, 1.0, band[2]);
        /* THE SENTENCE BOTH SECTIONS STATE, ASSERTED AS AREAS RATHER THAN RESTATED AS A COMMENT. "The sum of
           the two lines and the space between them equals the value of 'border-width'" is a claim that the
           three bands COVER this side with no overlap and no gap, which over one wedge is the same shape as
           the partition `dlr_border` holds the four wedges to — and like that one it is read off the
           VERTICES about to be handed to the path, so it is a statement about what the fill will see rather
           than about the fractions the bands were built from. THE DEFECT IT CATCHES IS A BAND CUT FROM THE
           WRONG PAIR OF RAYS: such a band still has an area and still looks like a band, and the three then
           overlap or leave a gap. The tolerance is `dlr_border`'s own, written against this WEDGE's area
           because that is the magnitude these twelve shoelace terms accumulate over. */
        DCHECKF(fabs(dlr_band_surplus((const double (*)[4][2])band, q)) <= 1e-9 * (dlr_quad_area(q) + 1.0),
                "a `double` side's two lines and the space between them miss the wedge they were cut from, "
                "which is %g device pixels, by %g. CSS 2.1 §8.5.3 \"Border style: 'border-top-style', "
                "'border-right-style', 'border-bottom-style', 'border-left-style', and 'border-style'\" "
                "requires that \"The sum of the two lines and the space between them equals the value of "
                "'border-width'\", so the three bands PARTITION the side — a SURPLUS is two of them "
                "overlapping and a SHORTFALL is a strip of the side nothing covers, and either is "
                "`dlr_border_subwedge` having interpolated something other than this wedge's two mitre "
                "diagonals",
                dlr_quad_area(q), dlr_band_surplus((const double (*)[4][2])band, q));
        /* AND THE SPACE IS WHAT MAKES IT TWO LINES, so a wedge with any area at all has one. Without this
           the arm is held only to a partition, and a split of [0, 1/2] and [1/2, 1] satisfies a partition
           EXACTLY while painting the side as one unbroken band — the single wrong answer that is invisible
           in every count this component reports, since two touching bands lay the same spans and the same
           pixels as the `solid` arm above. */
        DCHECKF(dlr_quad_area(q) <= 0.0 || dlr_quad_area((const double (*)[2])band[1]) > 0.0,
                "a `double` side cut from a wedge of %g device pixels left a space of %g between its two "
                "lines. CSS 2.1 §8.5.3 gives `double` as \"The border is two solid lines\" and "
                "css-backgrounds-3 §3.2 \"Line Patterns: the border-style properties\" as \"two parallel "
                "solid lines with some space between them\", so a space of zero draws them touching, which "
                "is ONE line and is this engine's `solid`",
                dlr_quad_area(q), dlr_quad_area((const double (*)[2])band[1]));
        raster_path_init(&p);
        dlr_quad(&p, (const double (*)[2])band[0]);
        dlr_quad(&p, (const double (*)[2])band[2]);
        dlr_fill(&p, &side->color, surface, count);
        raster_path_free(&p);
        return;
    case DISPLAY_BORDER_STYLE_DOTTED:
        DFAIL("a `dotted` border side reached the rasterizer, which draws every other CSS 2.1 §8.5.3 style — see "
              "core/paint/display_list_raster.h's residual. IT IS THE ONE STYLE WHOSE GEOMETRY IS NOT THIS "
              "ROAD'S: css-backgrounds-3 §3.2 \"Line Patterns: the border-style properties\" gives it as \"A "
              "series of round dots\", and a ROUND dot is `raster_path_ellipse`, whose vertices come off "
              "`cos` and `sin` — so it is the first ink here whose bytes are a function of the platform's "
              "math library, which is exactly the population core/graphics/raster_path.c's residual narrows "
              "its two-host agreement away from. WHAT THE NEXT DIFF BUILDS: that residual's answer first, and "
              "only then the dots; and a RHYTHM, which §3.2 leaves open in its own note — \"There is no "
              "control over the spacing of the dots and dashes, nor over the length of the dashes. "
              "Implementations are encouraged to choose a spacing that makes the corners symmetrical\"");
        return;
    case DISPLAY_BORDER_STYLE_DASHED:
        DFAIL("a `dashed` border side reached the rasterizer, which draws every other CSS 2.1 §8.5.3 style — see "
              "core/paint/display_list_raster.h's residual. THE SHAPE IS ALREADY THIS ROAD'S AND THE RHYTHM "
              "IS THE GAP: css-backgrounds-3 §3.2 \"Line Patterns: the border-style properties\" gives it as "
              "\"A series of square-ended dashes\", which is quadrilaterals and needs no curve, and then says "
              "in its own note that \"There is no control over the spacing of the dots and dashes, nor over "
              "the length of the dashes. Implementations are encouraged to choose a spacing that makes the "
              "corners symmetrical\". WHAT THE NEXT DIFF BUILDS: a dash length and gap picked from the side's "
              "used width and stated as this user agent's, distributed along the wedge's OUTER edge so that "
              "§3.2's symmetry note is satisfiable, with each dash clipped to its own wedge — a dash that "
              "crossed the mitre diagonal would paint into a neighbour's side, which is the overlap the "
              "wedges exist to remove");
        return;
    /* The four 3-D styles: each band of `dlr_side_bands` in its own tone, one fill per band as Blink draws one
       line per band. */
    case DISPLAY_BORDER_STYLE_GROOVE:
    case DISPLAY_BORDER_STYLE_RIDGE:
    case DISPLAY_BORDER_STYLE_INSET:
    case DISPLAY_BORDER_STYLE_OUTSET: {
        double bands[2][2];
        CssColor tone[2];
        int nb = dlr_side_bands(side, i, s, bands, tone);

        for (int k = 0; k < nb; k++) {
            dlr_border_subwedge(q, bands[k][0], bands[k][1], band[0]);
            raster_path_init(&p);
            dlr_quad(&p, (const double (*)[2])band[0]);
            dlr_fill(&p, &tone[k], surface, count);
            raster_path_free(&p);
        }
        return;
    }
    }
    /* A STYLE OUTSIDE THE VOCABULARY, WHICH THE DOOR ALREADY REFUSED. core/paint/display_list.c asserts
       `dl_border_style_is_defined` over every side of every border mark it appends, so this is unreachable
       and a crash here would be a second answer to a question that component already owns. THERE IS NO
       `default:` ABOVE ON PURPOSE: `-Wswitch` is what names this site the day an eleventh `<border-style>`
       value lands, and a `default:` would take that away. */
}

/* ONE BORDER MARK — CSS 2.1 §E.2 "Painting order"'s "border of element", all four sides, in the order
 * core/paint/display_list.h indexes them. */

/* The band between the edges `ta` and `tb` of the way in, clipped to the convex `clip` of `k` vertices, onto `p`. */
static void dlr_band_clipped(RasterPath *p, const DlrRRect *outer, const double w[4], double ta, double tb,
                             const double (*clip)[2], int k)
{
    DlrRRect ea = dlr_rrect_inset(outer, w, ta), eb = dlr_rrect_inset(outer, w, tb);
    DlrPoly a = { 0 }, b = { 0 }, c = { 0 };

    dlr_poly_of_rrect(&ea, false, &a);
    dlr_poly_of_rrect(&eb, true, &b);
    dlr_poly_clip(&a, clip, k, &c);
    dlr_poly_append(p, &c);
    dlr_poly_clip(&b, clip, k, &c);
    dlr_poly_append(p, &c);
    free(a.v);
    free(b.v);
    free(c.v);
}

/* A border whose visible sides are all `solid` in one colour, painted as one ring, the outer edge minus the
   inner, as Blink's BoxBorderPainter::PaintBorderFastPath draws it (DrawDRRect), square or rounded. Filled once,
   a translucent ring has no seam where two sides' wedges would each antialias the mitre. False when the sides
   differ, which dlr_border then cuts into regions. */
static bool dlr_border_ring(const DisplayMark *m, double s, RasterSurface *surface, DisplayListRasterCount *count)
{
    DlrRRect outer = dlr_mark_rrect(m, s), inner;
    const DisplayBorderSide *first = NULL;
    DlrPoly a = { 0 }, b = { 0 };
    RasterPath p;
    double w[4];
    int i;

    for (i = 0; i < 4; i++) {
        const DisplayBorderSide *side = &m->side[i];

        w[i] = side->width.px * s;
        if (side->width.px == 0.0) continue;
        if (side->style != DISPLAY_BORDER_STYLE_SOLID) return false;
        if (first == NULL) first = side;
        else if (!css_color_same(&side->color, &first->color)) return false;
    }
    if (first == NULL) return true;
    inner = dlr_rrect_inset(&outer, w, 1.0);
    dlr_poly_of_rrect(&outer, false, &a);
    dlr_poly_of_rrect(&inner, true, &b);
    raster_path_init(&p);
    dlr_poly_append(&p, &a);
    dlr_poly_append(&p, &b);
    dlr_fill(&p, &first->color, surface, count);
    raster_path_free(&p);
    free(a.v);
    free(b.v);
    return true;
}

/* Whether sides `i` and `j` are both solid lines of one colour, which one fill draws with no seam where they meet. */
static bool dlr_solid_with(const DisplayMark *m, int i, int j)
{
    const DisplayBorderSide *a = &m->side[i], *b = &m->side[j];

    return a->width.px != 0.0 && b->width.px != 0.0 && a->style == DISPLAY_BORDER_STYLE_SOLID &&
           b->style == DISPLAY_BORDER_STYLE_SOLID && css_color_same(&a->color, &b->color);
}

/* Whether solid side `i` was in the fill of a side before it. */
static bool dlr_solid_drawn(const DisplayMark *m, int i)
{
    for (int j = 0; j < i; j++)
        if (dlr_solid_with(m, j, i)) return true;
    return false;
}

/* The band from `from` to `to` of side `i` of a border whose corners are curved, onto `p`. */
static void dlr_rounded_band(RasterPath *p, const DisplayMark *m, const DlrRRect *outer, const double w[4],
                             const double centre[2], const double q[4][4][2], int i, double from, double to)
{
    double tri[3][3][2];
    int ntri = 0;

    /* Side i runs from corner i (its wedge's vertices 0 and 3) to corner i + 1 (vertices 1 and 2). */
    tri[ntri][0][0] = q[i][3][0]; tri[ntri][0][1] = q[i][3][1];
    tri[ntri][1][0] = q[i][2][0]; tri[ntri][1][1] = q[i][2][1];
    tri[ntri][2][0] = centre[0];  tri[ntri][2][1] = centre[1];
    ntri++;
    for (int j = -1; j <= 1; j += 2) {
        int n = (i + j + 4) % 4;
        const double *a = q[n][3], *b = q[n][2];
        double mid[2] = { (a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5 };
        const double *near = j < 0 ? b : a;

        if (m->side[n].width.px != 0.0) continue;
        tri[ntri][0][0] = j < 0 ? mid[0] : near[0];  tri[ntri][0][1] = j < 0 ? mid[1] : near[1];
        tri[ntri][1][0] = j < 0 ? near[0] : mid[0];  tri[ntri][1][1] = j < 0 ? near[1] : mid[1];
        tri[ntri][2][0] = centre[0];                 tri[ntri][2][1] = centre[1];
        ntri++;
    }
    dlr_band_clipped(p, outer, w, from, to, q[i], 4);
    for (int k = 0; k < ntri; k++) dlr_band_clipped(p, outer, w, from, to, (const double (*)[2])tri[k], 3);
}

/* A border whose corners are curved (css-backgrounds-3 §4.2 "Corner Shaping"): "All border styles ... follow
   the curve of the border". Each band is the area between two rounded edges, and each side paints the band
   inside its region: its mitred wedge `q[i]` plus the triangle from its inner edge to the padding box's centre, which
   together partition the box. §4.4 "Color and Style Transitions" leaves the transition's function open and
   asks that it be monotonic in the ratio of the widths; the mitre through the inner corner is that. "If one of
   these borders is zero-width, then the other border takes up the entire transitional area": a zero-width
   side's triangle goes half to each neighbour. */
static void dlr_border_rounded(const DisplayMark *m, double s, const DlrBorderEdges *e, const double q[4][4][2],
                               RasterSurface *surface, DisplayListRasterCount *count)
{
    DlrRRect outer = dlr_mark_rrect(m, s);
    double w[4], centre[2], bands[2][2];
    CssColor tone[2];
    RasterPath p;
    int i, j, nb;

    for (i = 0; i < 4; i++) w[i] = m->side[i].width.px * s;
    centre[0] = (e->xi0 + e->xi1) * 0.5;
    centre[1] = (e->yi0 + e->yi1) * 0.5;
    for (i = 0; i < 4; i++) {
        const DisplayBorderSide *side = &m->side[i];

        if (side->width.px == 0.0 || (side->style == DISPLAY_BORDER_STYLE_SOLID && dlr_solid_drawn(m, i))) continue;
        nb = dlr_side_bands(side, i, s, bands, tone);
        if (nb == 0) {
            dlr_border_side(side, i, s, q[i], surface, count);
            continue;
        }
        /* Bands of one colour share one fill (a `double` side's two lines, and solid sides); a groove's or ridge's two tones
           are two fills, one per line as Blink draws them. */
        raster_path_init(&p);
        for (int k = 0; k < nb; k++) {
            dlr_rounded_band(&p, m, &outer, w, centre, q, i, bands[k][0], bands[k][1]);
            for (j = i + 1; j < 4; j++)
                if (dlr_solid_with(m, i, j)) dlr_rounded_band(&p, m, &outer, w, centre, q, j, bands[k][0], bands[k][1]);
            if (k + 1 < nb && css_color_same(&tone[k], &tone[k + 1])) continue;
            dlr_fill(&p, &tone[k], surface, count);
            raster_path_free(&p);
            if (k + 1 < nb) raster_path_init(&p);
        }
    }
}

static void dlr_border(const DisplayMark *m, double s, RasterSurface *surface,
                       DisplayListRasterCount *count)
{
    DlrBorderEdges b;
    double q[4][4][2];
    double w, h, t, r, bw, l;
    DlrRRect box;
    int i;

    /* EVERY OPERAND BELOW IS THIS ENGINE'S OWN ARITHMETIC, which is the line CLAUDE.md draws for what a
       DCHECK may stand on: the rectangle is core/dom/element_view.c's `element_view_bounding_box_px` and the
       four widths are core/layout/used_value.c's `used_value_border_widths_px`, neither of which is a number
       a document declared. core/paint/display_list.c already asserts the widths non-negative at the append;
       what it does not ask, and what only a consumer that has both in one hand can, is whether the two
       DERIVATIONS AGREE. */
    DCHECKF(isfinite(m->rect[2].px) && m->rect[2].px >= 0.0 &&
            isfinite(m->rect[3].px) && m->rect[3].px >= 0.0,
            "a border mark's box is %g x %g CSS pixels — CSS 2.1 §8.1 \"Box dimensions\"' border edge is the "
            "outer edge of an AREA, so a negative or non-finite extent is core/dom/element_view.c's rectangle "
            "having lost an operand rather than a box any layout produced",
            m->rect[2].px, m->rect[3].px);
    box = dlr_mark_rrect(m, s);
    w = box.x1 - box.x0;
    h = box.y1 - box.y0;
    t = m->side[0].width.px * s;
    r = m->side[1].width.px * s;
    bw = m->side[2].width.px * s;
    l = m->side[3].width.px * s;
    /* THE TWO DERIVATIONS HELD TO EACH OTHER. CSS 2.1 §8.1 makes the border box the content box plus padding
       plus border on each axis and every one of those terms is non-negative, so the two widths on an axis
       cannot exceed the box — a border edge that did would put the padding edge INSIDE OUT, and the four
       wedges below would then be a bow tie whose nonzero winding paints a shape no cascade asked for rather
       than crashing. */
    DCHECKF(l + r <= w && t + bw <= h,
            "a border box of %g x %g device pixels carries used widths of %g/%g/%g/%g (top/right/bottom/left) "
            "— CSS 2.1 §8.1 \"Box dimensions\" makes the border box the content box plus padding plus border "
            "on each axis and all three are non-negative, so the two widths on an axis cannot exceed it. "
            "core/dom/element_view.c's rectangle and core/layout/used_value.c's widths are two derivations of "
            "ONE box and this is where they meet",
            w, h, t, r, bw, l);
    b.x0 = box.x0;
    b.y0 = box.y0;
    b.x1 = box.x1;
    b.y1 = box.y1;
    b.xi0 = b.x0 + l;
    b.yi0 = b.y0 + t;
    b.xi1 = b.x1 - r;
    b.yi1 = b.y1 - bw;
    dlr_border_wedges(&b, q);

    /* THE PARTITION, ASSERTED AGAINST A NUMBER THE WEDGES DID NOT PRODUCE. The four shoelace areas are read
       off the VERTICES about to be handed to the path; the right-hand side is the border area written as the
       difference of two products of EXTENTS, which shares no term with them. The two agree exactly in real
       arithmetic — the top and bottom wedges sum to (t+b)(2w-l-r)/2 and the left and right to (l+r)(2h-t-b)/2,
       whose total is wt+wb+hl+hr-(l+r)(t+b), which is w*h-(w-l-r)*(h-t-b).
       IT IS NOT A CHECK THAT CANNOT FAIL, AND THE DEFECT IT CATCHES IS THE ONE THIS ARM EXISTS TO AVOID: four
       side RECTANGLES sum to w(t+b)+h(l+r), which exceeds the border area by exactly (l+r)(t+b) — the four
       corner squares, counted twice — so the rectangle mistake shows up here as a surplus with a name rather
       than as ink whose winner is whichever loop ran last.
       THE TOLERANCE IS FLOATING-POINT AND NOT A MARGIN OF DESIGN. A shoelace over coordinates of magnitude
       `w` accumulates about `w*h * DBL_EPSILON` of representation error across its forty terms; a geometric
       surplus is (l+r)(t+b), which is at least the square of the smallest border width a display can carry
       and is many orders above it. */
    DCHECKF(fabs(dlr_wedge_surplus((const double (*)[4][2])q, w, h, t, r, bw, l)) <= 1e-9 * (w * h + 1.0),
            "the four mitred wedges of a border miss CSS 2.1 §8.1 \"Box dimensions\"' border area of %g device "
            "pixels by %g — the wedges PARTITION that area with no overlap and no gap, so a SURPLUS is the "
            "corners being covered twice (four side rectangles overlap by exactly (l+r)(t+b), which is %g "
            "here) and a SHORTFALL is a corner nothing covers",
            w * h - (w - l - r) * (h - t - bw),
            dlr_wedge_surplus((const double (*)[4][2])q, w, h, t, r, bw, l), (l + r) * (t + bw));

    /* Named residual. Not covered: translucent sides of different colours, whose regions each antialias the shared
       mitre, so the two composites there leave it darker than Blink's one per-side path. Next diff builds Blink's
       BoxBorderPainter per-side path for them (each side clipped to its region once, the mitre painted by one
       side). Absence shows as a mitre pixel darker than Chrome's where two translucent sides of different colours
       meet. */
    if (dlr_border_ring(m, s, surface, count)) return;
    if (!dlr_rrect_is_square(&(DlrRRect){ .r = { { m->radii[0][0].px, m->radii[0][1].px },
                                                  { m->radii[1][0].px, m->radii[1][1].px },
                                                  { m->radii[2][0].px, m->radii[2][1].px },
                                                  { m->radii[3][0].px, m->radii[3][1].px } } })) {
        dlr_border_rounded(m, s, &b, (const double (*)[4][2])q, surface, count);
        return;
    }
    for (i = 0; i < 4; i++) {
        RasterPath p;

        if (!dlr_solid_with(m, i, i)) {
            dlr_border_side(&m->side[i], i, s, q[i], surface, count);
            continue;
        }
        if (dlr_solid_drawn(m, i)) continue;
        raster_path_init(&p);
        for (int j = i; j < 4; j++)
            if (dlr_solid_with(m, i, j)) dlr_quad(&p, (const double (*)[2])q[j]);
        dlr_fill(&p, &m->side[i].color, surface, count);
        raster_path_free(&p);
    }
}

/* ONE PLACED CHARACTER — a code point to a glyph to an outline to the same `dlr_fill` every other kind goes
 * through. The three lengths are multiplied by `s` and nothing else is: display_list_raster.h's own rule is
 * that this file applies the ONE transform in the road, and core/css/font_metrics.h states the other side of
 * the same seam — its `em_px` is "how many of the destination's own pixels one em is", so "the ratio arrives
 * multiplied in, or it does not arrive". An empty outline (U+0020's) fills nothing. */
static bool dlr_ink_within(const double b[4], const RasterSurface *target, const RasterSurface *layer);

/* A span clipped to a device rectangle: each pixel's coverage is scaled by the fraction of it inside, and the
   clipped runs go to `sink`. */
typedef struct {
    RasterSpanFn sink;
    void *user;
    double x0, y0, x1, y1;
} DlrClip;

/* A coverage mask: one byte a pixel of the device box `w` by `h` at (`x`, `y`). */
typedef struct {
    uint8_t *px;
    int x, y, w, h;
    size_t spans, pixels;
} DlrCoverage;

static void dlr_coverage_span(void *user, int y, int x, int len, double coverage)
{
    DlrCoverage *k = user;

    CHECKF(y >= k->y && y - k->y < k->h && x >= k->x && len >= 1 && x - k->x <= k->w - len,
           "a mask span outside its mask: row %d, columns %d..%d of %dx%d at (%d, %d)", y, x, x + len - 1, k->w, k->h, k->x,
           k->y);
    k->spans++;
    k->pixels += (size_t)len;
    if (k->px != NULL)
        memset(k->px + (size_t)(y - k->y) * (size_t)k->w + (size_t)(x - k->x), (int)floor(coverage * 255.0 + 0.5), (size_t)len);
}

static void dlr_clip_span(void *user, int y, int x, int len, double coverage);
static void dlr_over_straight(uint8_t *q, const double c[3], double as);
static float *dlr_mask_kernel(double sigma, int *radius);

/* Whether a text's shadow is blurred at all: Skia blurs no mask whose Gaussian reaches a pixel or less. */
static bool dlr_text_blurs(const DisplayMark *m, double s) { return 1.5 * m->blur.px * s > 1.0; }

/* The shape `e` fills, cut by `clip` where there is one, with its coverage blurred by `m`'s radius and then painted: each
   glyph and each line of a text's shadow is one, as Skia blurs a mask apiece, so two that overlap darken each other. */
static void dlr_fill_blurred(const DisplayMark *m, double s, const RasterEdges *e, RasterFillRule rule, DlrClip *clip,
                             RasterSurface *surface, DisplayListRasterCount *count)
{
    DlrCoverage k = { 0 };
    int radius;
    double b[4] = { INFINITY, INFINITY, -INFINITY, -INFINITY };
    float *kernel = dlr_mask_kernel(m->blur.px * s * 0.5, &radius);
    uint8_t *across;

    for (size_t i = 0; i < e->n; i++) {
        b[0] = fmin(b[0], fmin(e->v[i].x0, e->v[i].x1));
        b[1] = fmin(b[1], fmin(e->v[i].y0, e->v[i].y1));
        b[2] = fmax(b[2], fmax(e->v[i].x0, e->v[i].x1));
        b[3] = fmax(b[3], fmax(e->v[i].y0, e->v[i].y1));
    }
    /* What can reach the surface: the shape and its blur, no further from the surface than the blur reaches. */
    b[0] = fmax(floor(b[0]) - radius, (double)surface->x - radius);
    b[1] = fmax(floor(b[1]) - radius, (double)surface->y - radius);
    b[2] = fmin(ceil(b[2]) + radius, (double)surface->x + surface->width + radius);
    b[3] = fmin(ceil(b[3]) + radius, (double)surface->y + surface->height + radius);
    if (!(b[2] > b[0]) || !(b[3] > b[1])) {
        lexbor_free(kernel);
        return;
    }
    k.x = (int)b[0];
    k.y = (int)b[1];
    k.w = (int)(b[2] - b[0]);
    k.h = (int)(b[3] - b[1]);
    if (surface->px != NULL) {
        k.px = lexbor_calloc((size_t)k.w * (size_t)k.h, 1);
        CHECK(k.px != NULL, "out of memory blurring a text's shadow");
    }
    if (clip != NULL) {
        clip->sink = dlr_coverage_span;
        clip->user = &k;
    }
    raster_fill(e, rule, k.x, k.y, k.w, k.h, clip != NULL ? dlr_clip_span : dlr_coverage_span, clip != NULL ? (void *)clip : &k);
    count->spans += k.spans;
    count->pixels += k.pixels;
    if (k.px != NULL && k.spans > 0) {
        across = lexbor_malloc((size_t)k.w * (size_t)k.h);
        CHECK(across != NULL, "out of memory blurring a text's shadow");
        for (int y = 0; y < k.h; y++) filter_effect_blur_line(across, k.px, k.w, k.h, 1, kernel, radius, false, y);
        for (int x = 0; x < k.w; x++) filter_effect_blur_line(k.px, across, k.w, k.h, 1, kernel, radius, true, x);
        lexbor_free(across);
        for (int y = surface->y > k.y ? surface->y : k.y; y < k.y + k.h && y < surface->y + surface->height; y++)
            for (int x = surface->x > k.x ? surface->x : k.x; x < k.x + k.w && x < surface->x + surface->width; x++)
                dlr_over_straight(raster_surface_at(surface, x, y), m->color.c,
                                  m->color.a * k.px[(size_t)(y - k.y) * (size_t)k.w + (size_t)(x - k.x)] / 255.0);
    }
    lexbor_free(k.px);
    lexbor_free(kernel);
}

static void dlr_glyph(const DisplayMark *m, double s, RasterSurface *surface, const RasterSurface *target,
                      DisplayListRasterCount *count)
{
    RasterPath p;
    double b[4];

    raster_path_init(&p);
    font_metrics_glyph_outline(m->glyph.face, m->glyph.glyph, m->glyph.em.px * s, m->glyph.origin_x.px * s,
                               m->glyph.origin_y.px * s, m->glyph.synthesis, &p);
    /* A glyph is the one kind whose visual rect is not its `rect`: display_list.c bounds it by the outline's
       control points, and a group's surface (`surface`, composited into `target`) holds that bound. */
    DCHECKF(target == NULL || !raster_path_control_bounds(&p, b) || dlr_ink_within(b, target, surface),
            "glyph %u's outline reaches outside the %dx%d group surface at (%d, %d) it is drawn into; the "
            "group's bounds are the list's union of its marks' visual rects", (unsigned)m->glyph.glyph,
            surface->width, surface->height, surface->x, surface->y);
    if (dlr_text_blurs(m, s)) {
        RasterEdges e;

        raster_edges_init(&e);
        raster_path_flatten(&p, RASTER_FLATTEN_TOLERANCE_PX, &e);
        dlr_fill_blurred(m, s, &e, RASTER_FILL_NONZERO, NULL, surface, count);
        raster_edges_free(&e);
    } else {
        dlr_fill(&p, &m->color, surface, count);
    }
    raster_path_free(&p);
}

/* WHAT ONE SPAN OF AN IMAGE MARK NEEDS — the bitmap, where the destination sits in DEVICE pixels, and the
   surface it lands on. `dx`, `dy`, `dw` and `dh` are the mark's rectangle already multiplied by the one
   transform in the road, which is display_list_raster.h's rule and is why nothing below multiplies again. */
typedef struct {
    const DisplayBitmap *bm;
    ImageOrientation     orientation;   /* the mark's: the bitmap is encoded, the rectangle drawn */
    uint32_t             ow, oh;        /* the bitmap's drawn size under `orientation` */
    RasterSurface       *surface;
    double               dx, dy, dw, dh;   /* the drawn image, or a background layer's first tile, in device pixels */
    double               sx, sy;           /* a background layer's steps between tiles, 0 where it does not repeat */
    bool                 tiled;
    bool                 filtered;         /* linear: the image is drawn at another size than its own, or off the pixel grid */
    bool                 wrap[2];          /* a background layer's tiles touch, so a sample past one's edge is the next's */
    uint32_t             block;            /* the image pixels a side of one pixel of the level the samples read */
    size_t               spans;
    size_t               pixels;
} DlrImagePaint;

static bool dlr_tile_axis(double p, double origin, double extent, double step, double *out);


/* Straight-alpha source-over of the colour `c` at alpha `as` onto the pixel `q`. */
static void dlr_over_straight(uint8_t *q, const double c[3], double as)
{
    double keep, ao;

    if (as <= 0.0) return;    /* a fully transparent source changes no byte */
    keep = ((double)q[3] / 255.0) * (1.0 - as);
    ao = as + keep;
    if (ao <= 0.0) { q[0] = q[1] = q[2] = q[3] = 0; return; }
    q[0] = raster_surface_quantize((c[0] * as + ((double)q[0] / 255.0) * keep) / ao);
    q[1] = raster_surface_quantize((c[1] * as + ((double)q[1] / 255.0) * keep) / ao);
    q[2] = raster_surface_quantize((c[2] * as + ((double)q[2] / 255.0) * keep) / ao);
    q[3] = raster_surface_quantize(ao);
}

/* The same of the straight bytes `src`, their alpha scaled by `coverage`. */
static void dlr_over(uint8_t *q, const uint8_t *src, double coverage)
{
    const double c[3] = { (double)src[0] / 255.0, (double)src[1] / 255.0, (double)src[2] / 255.0 };

    dlr_over_straight(q, c, ((double)src[3] / 255.0) * coverage);
}

/* Pixel (x, y) of the image's level: the mean of the `block` by `block` pixels it stands for, premultiplied, in the drawn
   orientation. A coordinate past an edge is the nearest pixel, or the other edge's where the axis wraps. */
static void dlr_level_pixel(const DlrImagePaint *p, long x, long y, double c[4])
{
    long w = (long)(p->ow / p->block), h = (long)(p->oh / p->block);

    w = w > 0 ? w : 1;
    h = h > 0 ? h : 1;
    x = p->wrap[0] ? (x % w + w) % w : x < 0 ? 0 : x >= w ? w - 1 : x;
    y = p->wrap[1] ? (y % h + h) % h : y < 0 ? 0 : y >= h ? h - 1 : y;
    c[0] = c[1] = c[2] = c[3] = 0.0;
    for (uint32_t j = 0; j < p->block; j++)
        for (uint32_t i = 0; i < p->block; i++) {
            uint32_t sx = (uint32_t)x * p->block + i, sy = (uint32_t)y * p->block + j, ex, ey;
            const uint8_t *q;

            if (sx >= p->ow) sx = p->ow - 1;
            if (sy >= p->oh) sy = p->oh - 1;
            image_orientation_source_pixel(p->orientation, p->bm->w, p->bm->h, sx, sy, &ex, &ey);
            q = p->bm->rgba + ((size_t)ey * (size_t)p->bm->w + (size_t)ex) * 4;
            for (int k = 0; k < 3; k++) c[k] += (double)q[k] * (double)q[3];
            c[3] += (double)q[3];
        }
    for (int k = 0; k < 3; k++) c[k] /= 255.0 * 255.0 * (double)p->block * (double)p->block;
    c[3] /= 255.0 * (double)p->block * (double)p->block;
}

/* The straight colour of the drawn image at (x, y), in its own pixels, by its mark's filter: the pixel there (the earlier
   one for a point between two), or linear between the four nearest pixels of the level, at the sixteenth Skia's sampler
   rounds a weight down to. */
static void dlr_image_sample(const DlrImagePaint *p, double x, double y, double c[4])
{
    double n[4][4], fx, fy;
    long x0, y0;

    if (!p->filtered) {
        dlr_level_pixel(p, (long)floor(x - 1.0 / 8192.0), (long)floor(y - 1.0 / 8192.0), c);
    } else {
        x = x / p->block - 0.5;
        y = y / p->block - 0.5;
        x0 = (long)floor(x);
        y0 = (long)floor(y);
        fx = floor((x - (double)x0) * 16.0) / 16.0;
        fy = floor((y - (double)y0) * 16.0) / 16.0;
        for (int k = 0; k < 4; k++) dlr_level_pixel(p, x0 + (k & 1), y0 + (k >> 1), n[k]);
        for (int k = 0; k < 4; k++)
            c[k] = (n[0][k] * (1.0 - fx) + n[1][k] * fx) * (1.0 - fy) + (n[2][k] * (1.0 - fx) + n[3][k] * fx) * fy;
    }
    if (c[3] > 0.0)
        for (int k = 0; k < 3; k++) c[k] /= c[3];
}

/* ONE RUN OF AN IMAGE, COMPOSITED. This is `raster_paint_span`'s job with a PER-PIXEL source instead of one
 * colour, and it is a second sink rather than a parameter on that one for the reason core/graphics/
 * raster_surface.h gives about keeping its own counters: a sink that sometimes read a colour and sometimes
 * sampled a bitmap would be one function answering two questions, and the branch would be asked once per
 * pixel of every fill in the engine.
 *
 * THE COVERAGE IS THE RASTERIZER'S AND THE SAMPLE IS THIS FUNCTION'S, which is the split that keeps an
 * image's EDGES identical to every other mark's. `raster_fill` computes analytic coverage for the destination
 * rectangle exactly as it does for a `DISPLAY_MARK_FILL_RECT`, so an image whose edges do not land on pixel
 * boundaries is antialiased by the same code that antialiases a background — and this sink multiplies that
 * coverage into the SAMPLE's own alpha rather than deciding either of them.
 *
 * SOURCE-OVER ON STRAIGHT ALPHA, which is the operator core/graphics/raster_surface.c states and which
 * core/image/image_decoder.h's output is already in — "non-premultiplied RGBA8" in its own words — so there is no
 * un-premultiply here and there must not be one: a divide by a zero alpha is how a fully transparent source
 * pixel becomes a NaN colour. */
static void dlr_image_span(void *user, int y, int x, int len, double coverage)
{
    DlrImagePaint *p = (DlrImagePaint *)user;
    const RasterSurface *s;
    double tx = 0.0, ty = (double)y + 0.5 - p->dy;
    uint8_t *row;
    int i;

    DCHECK(p != NULL && p->surface != NULL, "an image span with no surface under it");
    s = p->surface;
    if (p->tiled && !dlr_tile_axis((double)y + 0.5, p->dy, p->dh, p->sy, &ty)) ty = -1.0;
    /* THE SAME TWO ASSERTIONS core/graphics/raster_surface.c MAKES AND FOR THE SAME REASONS, which is this
       sink discharging that file's contract rather than restating it: the bounds are a `CHECK` because the
       loop below WRITES through `x` and `y` in release as well as in dev, and the coverage is a `DCHECK`
       because a coverage out of range is a wrong PIXEL and not a wrong ADDRESS. Neither operand is a
       document's: both are numbers core/graphics/rasterizer.c computed from a region this codebase
       allocated. */
    CHECKF(y >= s->y && y - s->y < s->height && x >= s->x && len >= 1 && x - s->x <= s->width - len,
           "an image span outside the surface it is being composited into — row %d, columns %d..%d of a %dx%d "
           "surface at (%d, %d)", y, x, x + len - 1, s->width, s->height, s->x, s->y);
    DCHECKF(coverage > 0.0 && coverage <= 1.0,
            "an image span of coverage %g — a run of zero coverage is ink nothing downstream could tell from "
            "its absence and is not emitted, and a coverage above one is a fold that did not saturate",
            coverage);
    if (s->px == NULL) return;

    p->spans++;
    p->pixels += (size_t)len;

    row = raster_surface_at(s, x, y);
    for (i = 0; i < len; i++) {
        uint8_t *q = row + (size_t)i * 4;
        double c[4];

        tx = (double)x + (double)i + 0.5 - p->dx;
        /* A pixel between a background layer's tiles is none of theirs. */
        if (p->tiled && (ty < 0.0 || !dlr_tile_axis((double)x + (double)i + 0.5, p->dx, p->dw, p->sx, &tx))) continue;
        dlr_image_sample(p, tx * (double)p->ow / p->dw, ty * (double)p->oh / p->dh, c);
        dlr_over_straight(q, c, c[3] * coverage);
    }
}

/* ONE IMAGE — its destination rectangle through the same path road every other rectangle takes, filled by the
   sampling sink above. The four lengths are multiplied by `s` and nothing else is, which is
   display_list_raster.h's own rule.
   A ZERO-AREA DESTINATION LAYS NO INK AND IS NOT AN ERROR: a replaced element whose used width or height is
   zero is a legitimate box CSS 2.1 §10.3 admits, and `raster_fill` would emit no span for it anyway — the
   early return is what keeps the division in the sampler above from being asked about a zero extent. */
static double dlr_overlap(double a0, double a1, double b0, double b1)
{
    double lo = a0 > b0 ? a0 : b0, hi = a1 < b1 ? a1 : b1;

    return hi > lo ? hi - lo : 0.0;
}

static void dlr_clip_span(void *user, int y, int x, int len, double coverage)
{
    const DlrClip *c = user;
    double fy = dlr_overlap(y, y + 1.0, c->y0, c->y1);
    int px = x, end = x + len;

    if (fy <= 0) return;
    if (px < (int)floor(c->x0)) px = (int)floor(c->x0);
    if (end > (int)ceil(c->x1)) end = (int)ceil(c->x1);
    while (px < end) {
        double fx = dlr_overlap(px, px + 1.0, c->x0, c->x1);

        if (fx >= 1.0) {
            int run = end < (int)floor(c->x1) ? end : (int)floor(c->x1);

            c->sink(c->user, y, px, run - px, coverage * fy);
            px = run;
            continue;
        }
        if (fx > 0) c->sink(c->user, y, px, 1, coverage * fx * fy);
        px++;
    }
}

static double dlr_dither(int x, int y);
static void dlr_over_dithered(uint8_t *q, const CssColor *col, double coverage, int x, int y);

/* One path mark's gradient sampler: each covered device pixel's centre is mapped back into the gradient's
   coordinates (`inv`, the inverse of device scale, path matrix and gradient matrix) and coloured there. */
typedef struct {
    const SvgGradient *g;
    double inv[6];
    const int *page;   /* the mark's place's DisplayStand.page */
    RasterSurface *surface;
    size_t spans, pixels;
} DlrServerPaint;

static void dlr_server_span(void *user, int y, int x, int len, double coverage)
{
    DlrServerPaint *p = user;
    const RasterSurface *s = p->surface;
    double cy = (double)y + 0.5;

    CHECKF(y >= s->y && y - s->y < s->height && x >= s->x && len >= 1 && x - s->x <= s->width - len,
           "a gradient path span outside its surface: row %d, columns %d..%d of %dx%d at (%d, %d)", y, x,
           x + len - 1, s->width, s->height, s->x, s->y);
    DCHECKF(coverage > 0.0 && coverage <= 1.0, "a gradient path span of coverage %g", coverage);
    p->spans++;
    p->pixels += (size_t)len;
    if (s->px == NULL) return;
    for (int i = 0; i < len; i++) {
        double cx = (double)(x + i) + 0.5;
        CssColor col;

        if (!svg_gradient_color_at(p->g, p->inv[0] * cx + p->inv[2] * cy + p->inv[4],
                                   p->inv[1] * cx + p->inv[3] * cy + p->inv[5], &col))
            continue;
        dlr_over_dithered(raster_surface_at(s, x + i, y), &col, coverage, x + i + p->page[0], y + p->page[1]);
    }
}

/* SVG 2 §13.4 "Fill properties" and §13.5.7 "Computing the shape of the stroke" for one path mark: the path is
   mapped to device pixels (its matrix, then the device scale), filled under its rule or stroked in its user
   space, and the coverage clipped to the mark's rectangle, which its producer sets to the clip SVG 2 §6.8 "User
   agent style sheet"'s `svg:not(:root) { overflow: hidden; }` makes of the viewport. */
static void dlr_path(const DisplayMark *m, const DisplayList *dl, double s, const int page[2], RasterSurface *surface,
                     DisplayListRasterCount *count)
{
    const DisplayPath *p = display_list_path(dl, m->path);
    double M[6] = { p->m[0] * s, p->m[1] * s, p->m[2] * s, p->m[3] * s, p->m[4] * s, p->m[5] * s };
    RasterPath view;
    RasterEdges e;
    RasterPaint paint;
    DlrServerPaint server;
    DlrClip clip;

    DCHECKF(m->color.space == CSS_COLOR_SPACE_SRGB, "a path mark's colour reached the rasterizer in colour "
            "space %d rather than sRGB", (int)m->color.space);
    raster_path_init(&view);
    raster_edges_init(&e);
    if (p->stroke) {
        RasterStroke st = { p->width, (RasterLineCap)p->cap, (RasterLineJoin)p->join, p->miter_limit,
                            p->dash_n ? p->v + p->ops : NULL, p->dash_n, p->dash_offset };

        view.v = p->v;
        view.n = p->ops;
        raster_path_stroke(&view, M, &st, RASTER_FLATTEN_TOLERANCE_PX, &e);
        view.v = NULL;
        view.n = 0;
    } else {
        /* every op but CLOSE is coordinate pairs, and the list holds no ARC (display_list_add_path) */
        double *v = malloc((p->ops ? p->ops : 1) * sizeof *v);
        size_t i = 0;

        CHECK(v != NULL, "paint: OOM mapping a path to device pixels");
        while (i < p->ops) {
            int w = canvas_path_op_width((CanvasPathOp)(int)p->v[i]);

            v[i] = p->v[i];
            for (int k = 1; k + 1 < w; k += 2) {
                double x = p->v[i + k], y = p->v[i + k + 1];

                v[i + k] = M[0] * x + M[2] * y + M[4];
                v[i + k + 1] = M[1] * x + M[3] * y + M[5];
            }
            i += (size_t)w;
        }
        view.v = v;
        view.n = view.cap = p->ops;
        raster_path_flatten(&view, RASTER_FLATTEN_TOLERANCE_PX, &e);
        raster_path_free(&view);
    }
    raster_paint_init(&paint, surface, m->color.c[0], m->color.c[1], m->color.c[2], m->color.a);
    clip.sink = raster_paint_span;
    clip.user = &paint;
    if (p->server.nstops > 0) {
        /* Device = scale · path matrix · gradient matrix, inverted for the sampler. */
        const double *g = p->server.m;
        double D[6] = { M[0] * g[0] + M[2] * g[1], M[1] * g[0] + M[3] * g[1], M[0] * g[2] + M[2] * g[3],
                        M[1] * g[2] + M[3] * g[3], M[0] * g[4] + M[2] * g[5] + M[4],
                        M[1] * g[4] + M[3] * g[5] + M[5] };
        double det = D[0] * D[3] - D[1] * D[2];

        /* A singular map paints a gradient over no area of its own coordinates: nothing is drawn. */
        if (!(fabs(det) > 0.0) || !isfinite(det)) {
            raster_edges_free(&e);
            return;
        }
        server.g = &p->server;
        server.inv[0] = D[3] / det;
        server.inv[1] = -D[1] / det;
        server.inv[2] = -D[2] / det;
        server.inv[3] = D[0] / det;
        server.inv[4] = (D[2] * D[5] - D[3] * D[4]) / det;
        server.inv[5] = (D[1] * D[4] - D[0] * D[5]) / det;
        server.page = page;
        server.surface = surface;
        server.spans = server.pixels = 0;
        clip.sink = dlr_server_span;
        clip.user = &server;
    }
    clip.x0 = m->rect[0].px * s;
    clip.y0 = m->rect[1].px * s;
    clip.x1 = (m->rect[0].px + m->rect[2].px) * s;
    clip.y1 = (m->rect[1].px + m->rect[3].px) * s;
    if (dlr_text_blurs(m, s)) {
        dlr_fill_blurred(m, s, &e, p->stroke ? RASTER_FILL_NONZERO : (RasterFillRule)p->fill_rule, &clip, surface, count);
        raster_edges_free(&e);
        return;
    }
    raster_fill(&e, p->stroke ? RASTER_FILL_NONZERO : (RasterFillRule)p->fill_rule, surface->x, surface->y,
                surface->width, surface->height, dlr_clip_span, &clip);
    raster_edges_free(&e);
    count->spans += p->server.nstops > 0 ? server.spans : paint.spans;
    count->pixels += p->server.nstops > 0 ? server.pixels : paint.pixels;
}

/* The tiles of a background layer stand on the box whose edges `whole_px` moved to `b`, and one as large as the mark's
   rectangle stays so. */
static void dlr_place_tile(const DisplayMark *m, const DlrRRect *b, double s, DisplayPx tile[4], DisplayPx step[2])
{
    for (int k = 0; k < 2; k++) {
        double extent = (k ? b->y1 - b->y0 : b->x1 - b->x0) / s;

        tile[k].px += (k ? b->y0 : b->x0) / s - m->rect[k].px;
        if (tile[2 + k].px != m->rect[2 + k].px) continue;
        if (step[k].px == tile[2 + k].px) step[k].px = extent;
        tile[2 + k].px = extent;
    }
}

static void dlr_image(const DisplayMark *m, const DisplayList *dl, double s, RasterSurface *surface,
                      DisplayListRasterCount *count)
{
    DlrImagePaint paint;
    DlrRRect box;
    RasterPath p;
    RasterEdges e;
    size_t nspans;
    bool one;

    paint.bm = display_list_bitmap(dl, m->image.bitmap);
    paint.orientation = m->image.orientation;
    image_orientation_drawn_size(paint.orientation, paint.bm->w, paint.bm->h, &paint.ow, &paint.oh);
    paint.surface = surface;
    box = dlr_mark_rrect(m, s);
    paint.dx = box.x0;
    paint.dy = box.y0;
    paint.dw = box.x1 - box.x0;
    paint.dh = box.y1 - box.y0;
    paint.tiled = m->tile != 0;
    paint.sx = paint.sy = 0.0;
    if (paint.tiled) {
        DisplayTile t = dl->tile[m->tile - 1];

        dlr_place_tile(m, &box, s, t.tile, t.step);
        paint.dx = t.tile[0].px * s;
        paint.dy = t.tile[1].px * s;
        paint.dw = t.tile[2].px * s;
        paint.dh = t.tile[3].px * s;
        paint.sx = t.step[0].px * s;
        paint.sy = t.step[1].px * s;
    }
    paint.spans = 0;
    paint.pixels = 0;
    if (!(paint.dw > 0.0) || !(paint.dh > 0.0)) return;
    paint.filtered = m->image.filter != DISPLAY_IMAGE_FILTER_NEAREST &&
                     (paint.dw != (double)paint.ow || paint.dh != (double)paint.oh || paint.dx != floor(paint.dx) ||
                      paint.dy != floor(paint.dy));
    /* A layer one tile covers is that image drawn once, whose edges repeat nothing. */
    one = box.x0 >= paint.dx && box.x1 <= paint.dx + paint.dw && box.y0 >= paint.dy && box.y1 <= paint.dy + paint.dh;
    paint.wrap[0] = paint.tiled && !one && paint.sx == paint.dw;
    paint.wrap[1] = paint.tiled && !one && paint.sy == paint.dh;
    paint.block = 1;
    while (paint.filtered && m->image.filter == DISPLAY_IMAGE_FILTER_MIPMAP &&
           (double)(paint.ow / (paint.block * 2)) >= paint.dw && (double)(paint.oh / (paint.block * 2)) >= paint.dh)
        paint.block *= 2;
    /* A slot whose image's decoder produced no frame (display_list_reserve_bitmap) composites nothing. */
    if (paint.bm->rgba == NULL) return;

    raster_path_init(&p);
    dlr_rrect_contour(&p, &box);
    raster_edges_init(&e);
    raster_path_flatten(&p, RASTER_FLATTEN_TOLERANCE_PX, &e);
    nspans = raster_fill(&e, RASTER_FILL_NONZERO, surface->x, surface->y, surface->width, surface->height,
                         dlr_image_span, &paint);
    /* TWO COUNTERS HELD TO EACH OTHER, which is `dlr_fill`'s own identity one kind over: a fill that emitted
       runs nobody received and a fill that emitted none are the same number at the caller, and two counts
       that must agree are not. A run this sink DROPPED for a transparent source still arrives here, because
       the drop is per PIXEL and the span was received. */
    DCHECKF(nspans == paint.spans,
            "an image fill emitted %zu runs and the sampler received %zu", nspans, paint.spans);
    raster_edges_free(&e);
    raster_path_free(&p);
    count->spans += paint.spans;
    count->pixels += paint.pixels;
}

/* One gradient mark's sampler: each covered device pixel's centre, in client CSS pixels, is taken into its tile
   and coloured from the gradient line there. */
typedef struct {
    const DisplayGradient *gr;
    double s;
    const int *page;   /* the mark's place's DisplayStand.page */
    RasterSurface *surface;
    size_t spans, pixels;
} DlrGradientPaint;

/* A coordinate into its tile along one axis: the tile repeats every `step`, or there is one tile where `step` is
   zero. False where the point falls in no tile (outside a lone tile, or in §2.4's `space` gap). */
static bool dlr_tile_axis(double p, double origin, double extent, double step, double *out)
{
    double u = p - origin;

    if (step > 0.0) {
        u = fmod(u, step);
        if (u < 0.0) u += step;
    }
    *out = u;
    return u >= 0.0 && u < extent;
}

/* Skia's 8x8 ordered dither (SkRasterPipeline_opts.h's `dither` stage, which Chrome 155 runs on a gradient:
   paint3-chrome/gradient-chrome155.png's first row alternates #FB0003/#FC0003): a threshold in (-0.5, 0.5) of
   one 8-bit step, from the low three bits of x and of x ^ y, the pixel's place in its layer (DisplayStand.page). */
static double dlr_dither(int x, int y)
{
    unsigned X = (unsigned)x, Y = (unsigned)y ^ X;
    unsigned m = (Y & 1u) << 5 | (X & 1u) << 4 | (Y & 2u) << 2 | (X & 2u) << 1 | (Y & 4u) >> 1 | (X & 4u) >> 2;

    return ((double)m * (2.0 / 128.0) - 63.0 / 128.0) / 255.0;
}

/* Source-over of a gradient's colour `col` on the bytes `q` of the pixel at (x, y) of its layer, on straight alpha,
   `dlr_image_span`'s operator: the colour is premultiplied, dithered and clamped to [0, alpha] as Skia's pipeline
   does before its blend. */
static void dlr_over_dithered(uint8_t *q, const CssColor *col, double coverage, int x, int y)
{
    double c[3], a = fmin(1.0, fmax(0.0, col->a)), as, ad, keep, ao;
    int k;

    for (k = 0; k < 3; k++) {
        c[k] = fmin(1.0, fmax(0.0, col->c[k])) * a + dlr_dither(x, y);
        c[k] = fmin(a, fmax(0.0, c[k]));
    }
    as = a * coverage;
    if (as <= 0.0) return;
    ad = (double)q[3] / 255.0;
    keep = ad * (1.0 - as);
    ao = as + keep;
    for (k = 0; k < 3; k++) q[k] = raster_surface_quantize((c[k] * coverage + ((double)q[k] / 255.0) * keep) / ao);
    q[3] = raster_surface_quantize(ao);
}

/* One gradient image's sampler, through `dlr_over_dithered`. */
static void dlr_gradient_span(void *user, int y, int x, int len, double coverage)
{
    DlrGradientPaint *p = (DlrGradientPaint *)user;
    const DisplayGradient *gr = p->gr;
    const RasterSurface *s = p->surface;
    double cy = ((double)y + 0.5) / p->s, v;
    bool row;
    int i;

    CHECKF(y >= s->y && y - s->y < s->height && x >= s->x && len >= 1 && x - s->x <= s->width - len,
           "a gradient span outside its surface: row %d, columns %d..%d of %dx%d at (%d, %d)", y, x, x + len - 1,
           s->width, s->height, s->x, s->y);
    DCHECKF(coverage > 0.0 && coverage <= 1.0, "a gradient span of coverage %g", coverage);
    p->spans++;
    p->pixels += (size_t)len;
    if (s->px == NULL) return;
    row = dlr_tile_axis(cy, gr->tile[1].px, gr->tile[3].px, gr->step[1].px, &v);
    if (!row) return;
    for (i = 0; i < len; i++) {
        double cx = ((double)(x + i) + 0.5) / p->s, u;
        CssColor col;

        if (!dlr_tile_axis(cx, gr->tile[0].px, gr->tile[2].px, gr->step[0].px, &u)) continue;
        col = css_gradient_used_color_at(&gr->g, css_gradient_used_line_position(&gr->g, u, v));
        dlr_over_dithered(raster_surface_at(s, x + i, y), &col, coverage, x + i + p->page[0], y + p->page[1]);
    }
}

/* One gradient mark: its painting area, clipped to its corners' curves, filled by the sampler above. */
static void dlr_gradient(const DisplayMark *m, const DisplayList *dl, double s, const int page[2], RasterSurface *surface,
                         DisplayListRasterCount *count)
{
    DlrRRect b = dlr_mark_rrect(m, s);
    DisplayGradient placed = *display_list_gradient(dl, m->gradient);
    DlrGradientPaint paint = { &placed, s, page, surface, 0, 0 };
    RasterPath p;
    RasterEdges e;
    size_t nspans;

    if (!(b.x1 > b.x0) || !(b.y1 > b.y0)) return;
    dlr_place_tile(m, &b, s, placed.tile, placed.step);
    raster_path_init(&p);
    if (dlr_rrect_is_square(&b)) raster_path_rect(&p, b.x0, b.y0, b.x1 - b.x0, b.y1 - b.y0);
    else dlr_rrect_contour(&p, &b);
    raster_edges_init(&e);
    raster_path_flatten(&p, RASTER_FLATTEN_TOLERANCE_PX, &e);
    nspans = raster_fill(&e, RASTER_FILL_NONZERO, surface->x, surface->y, surface->width, surface->height,
                         dlr_gradient_span, &paint);
    DCHECKF(nspans == paint.spans, "a gradient fill emitted %zu runs and the sampler received %zu", nspans,
            paint.spans);
    raster_edges_free(&e);
    raster_path_free(&p);
    count->spans += paint.spans;
    count->pixels += paint.pixels;
}

/* A run of rows of a shadow's shape whose two edges stand still, and the share of the open pixel row it blurs into. */
typedef struct { double weight, x0, x1; } DlrShadowRun;

/* The taps of a blur of less than 2 pixels' deviation on each side of its middle one, at most. */
#define DLR_BLUR_TAPS 5

/* A shadow's blur in device pixels: three boxes `box` wide in a row, or `taps` weights a pixel apart from the middle one
   out. One tap alone is a hard edge. */
typedef struct { double box, tap[DLR_BLUR_TAPS]; int taps; } DlrBlur;

/* One shadow mark's sampler. */
typedef struct {
    DlrRRect shape;
    DlrBlur blur;
    bool inset;
    const CssColor *color;
    RasterSurface *surface;
    DlrShadowRun *run;
    size_t n, cap;
    int row;
    bool open;
    size_t spans, pixels;
} DlrShadowPaint;

/* The modified Bessel function I_n over e^x, which the discrete Gaussian of variance `x` takes `n` pixels out. */
static double dlr_bessel_tap(int n, double x)
{
    double term = exp(-x), sum = 0.0;

    for (int k = 1; k <= n; k++) term *= x / 2.0 / k;
    for (int k = 0; k < 24; k++) {
        sum += term;
        term *= x * x / 4.0 / ((double)(k + 1) * (k + 1 + n));
    }
    return sum;
}

/* css-backgrounds-3 §6.1.2 "Blurring Shadow Edges" asks for a Gaussian whose standard deviation is half the blur radius,
   within 5%. These are Chrome 159's, as measured from it: three boxes of twice the deviation over a square box a margin
   wider than the blur (`plain`), three of filter-effects-1 §9.14's width over any other shape, and below 2 pixels there a
   discrete Gaussian whose taps under a hundredth are dropped. */
static DlrBlur dlr_blur_of(double sigma, bool plain)
{
    DlrBlur b = { .tap = { 1.0 }, .taps = 1 };
    double w = floor(sigma * 3.0 * sqrt(2.0 * M_PI) / 4.0 + 0.5), sum;

    if (sigma <= 0.0) return b;
    if (plain) {
        b.box = 2.0 * sigma;
    } else if (sigma >= 2.0) {
        b.box = fmod(w, 2.0) != 0.0 ? w : w + 1.0 / 3.0;    /* an even width runs one box of the next one */
    } else {
        sum = b.tap[0] = dlr_bessel_tap(0, sigma * sigma);
        for (double v; b.taps < DLR_BLUR_TAPS && (v = dlr_bessel_tap(b.taps, sigma * sigma)) > 0.01; b.taps++) {
            b.tap[b.taps] = v;
            sum += 2.0 * v;
        }
        for (int k = 0; k < b.taps; k++) b.tap[k] /= sum;
    }
    return b;
}

/* The weights of a mask's blur from the middle one out, `*radius` + 1 of them, freed with lexbor_free. */
static float *dlr_mask_kernel(double sigma, int *radius)
{
    DlrBlur b;
    float *k;

    if (sigma >= 2.0) return filter_effect_blur_kernel(sigma, true, radius);
    b = dlr_blur_of(sigma, false);
    k = lexbor_malloc((size_t)b.taps * sizeof *k);
    CHECK(k != NULL, "a blur's kernel could not be allocated");
    for (int i = 0; i < b.taps; i++) k[i] = (float)b.tap[i];
    *radius = b.taps - 1;
    return k;
}

/* How far from an edge the blur reaches. */
static double dlr_blur_extent(const DlrBlur *b) { return b->box > 0.0 ? 1.5 * b->box : b->taps - 0.5; }

/* The share of a blurred edge's filled side at `t` pixels inside it: the three boxes integrated, or each tap's share of its
   own pixel. */
static double dlr_blur_share(double t, const DlrBlur *b)
{
    double u, q = 0.0;

    if (b->box <= 0.0) {
        for (int k = 1 - b->taps; k < b->taps; k++) q += b->tap[abs(k)] * fmin(1.0, fmax(0.0, t + k + 0.5));
        return q;
    }
    u = t / b->box;
    if (u >= 1.5) return 1.0;
    if (u <= -1.5) return 0.0;
    if (fabs(u) <= 0.5) return 0.5 + 0.75 * u - u * u * u / 3.0;
    q = 1.5 - fabs(u);
    q = q * q * q / 6.0;
    return u > 0.0 ? 1.0 - q : q;
}

static void dlr_shadow_run(DlrShadowPaint *p, double cy, double y0, double y1, double x0, double x1)
{
    double w = dlr_blur_share(cy - y0, &p->blur) - dlr_blur_share(cy - y1, &p->blur);

    if (!(w > 0.0) || !(x1 > x0)) return;
    if (p->n == p->cap) {
        p->cap = p->cap ? p->cap * 2 : 32;
        p->run = realloc(p->run, p->cap * sizeof *p->run);
        CHECK(p->run != NULL, "out of memory reading a shadow's rows");
    }
    p->run[p->n++] = (DlrShadowRun){ w, x0, x1 };
}

/* How far a corner of radii `h` by `v` cuts its edge in, `d` below the end of its curve's straight side. */
static double dlr_corner_cut(double h, double v, double d)
{
    double t = v > 0.0 && d > 0.0 ? fmin(1.0, d / v) : 0.0;

    return h * (1.0 - sqrt(1.0 - t * t));
}

/* The runs of the shape's rows that reach pixel row `y`: the rows between the corners as one, and the corners' in steps an
   eighth of the blur's box, so their count is bounded whatever the radii and the blur are. */
static void dlr_shadow_open_row(DlrShadowPaint *p, int y)
{
    const DlrRRect *b = &p->shape;
    double cy = (double)y + 0.5, span = dlr_blur_extent(&p->blur);
    double step = p->blur.box > 0.0 ? p->blur.box / 8.0 : 1.0 / 16.0;
    double top = b->y0 + fmax(b->r[0][1], b->r[1][1]), bottom = b->y1 - fmax(b->r[2][1], b->r[3][1]);

    p->row = y;
    p->open = true;
    p->n = 0;
    bottom = fmax(bottom, top);
    dlr_shadow_run(p, cy, top, bottom, b->x0, b->x1);
    for (int half = 0; half < 2; half++) {
        double from = fmax(half ? bottom : b->y0, cy - span), to = fmin(half ? b->y1 : top, cy + span);

        for (double v = from; v < to; v += step) {
            double e = fmin(v + step, to), mid = (v + e) * 0.5, l, r;

            if (half) {
                l = dlr_corner_cut(b->r[3][0], b->r[3][1], mid - (b->y1 - b->r[3][1]));
                r = dlr_corner_cut(b->r[2][0], b->r[2][1], mid - (b->y1 - b->r[2][1]));
            } else {
                l = dlr_corner_cut(b->r[0][0], b->r[0][1], b->y0 + b->r[0][1] - mid);
                r = dlr_corner_cut(b->r[1][0], b->r[1][1], b->y0 + b->r[1][1] - mid);
            }
            dlr_shadow_run(p, cy, v, e, b->x0 + l, b->x1 - r);
        }
    }
}

static void dlr_shadow_span(void *user, int y, int x, int len, double coverage)
{
    DlrShadowPaint *p = user;
    const RasterSurface *s = p->surface;

    CHECKF(y >= s->y && y - s->y < s->height && x >= s->x && len >= 1 && x - s->x <= s->width - len,
           "a shadow span outside its surface: row %d, columns %d..%d of %dx%d at (%d, %d)", y, x, x + len - 1, s->width,
           s->height, s->x, s->y);
    DCHECKF(coverage > 0.0 && coverage <= 1.0, "a shadow span of coverage %g", coverage);
    p->spans++;
    p->pixels += (size_t)len;
    if (s->px == NULL) return;
    if (!p->open || p->row != y) dlr_shadow_open_row(p, y);
    for (int i = 0; i < len; i++) {
        double cx = (double)(x + i) + 0.5, a = 0.0;

        for (size_t k = 0; k < p->n; k++)
            a += p->run[k].weight * (dlr_blur_share(cx - p->run[k].x0, &p->blur) -
                                     dlr_blur_share(cx - p->run[k].x1, &p->blur));
        a = fmin(1.0, fmax(0.0, a));
        dlr_over_straight(raster_surface_at(s, x + i, y), p->color->c, p->color->a * (p->inset ? 1.0 - a : a) * coverage);
    }
}

/* A box's rounded edge that the list holds, at `s` device pixels per CSS pixel. */
static DlrRRect dlr_list_rrect(const DisplayRRect *r, double s)
{
    DlrRRect b = { .x0 = r->rect[0].px * s, .y0 = r->rect[1].px * s };

    b.x1 = b.x0 + r->rect[2].px * s;
    b.y1 = b.y0 + r->rect[3].px * s;
    for (int c = 0; c < 4; c++) {
        b.r[c][0] = r->radii[c][0].px * s;
        b.r[c][1] = r->radii[c][1].px * s;
    }
    return b;
}

/* One shadow mark (css-backgrounds-3 §6.1.1 "Shadow Shape, Spread, and Knockout"): an outer one is its blurred shape
   "clipped inside the border-box of the element", an inset one what lies round its blurred opening, "clipped outside the
   padding box". Its shape was measured from a box whose edges are drawn at whole pixels, so it moves as they do. */
static void dlr_shadow(const DisplayMark *m, const DisplayList *dl, double s, RasterSurface *surface,
                       DisplayListRasterCount *count)
{
    DlrRRect area = dlr_mark_rrect(m, s), box = dlr_list_rrect(&dl->rrect[m->shadow_box - 1], s);
    DlrRRect *from = m->shadow_inset ? &area : &box, *shape = m->shadow_inset ? &box : &area, was = *from;
    DlrShadowPaint paint = { .inset = m->shadow_inset, .color = &m->color, .surface = surface };
    double sigma = m->blur.px * s * 0.5, out;
    bool plain;
    size_t nspans;
    RasterPath p;
    RasterEdges e;

    if (m->whole_px) {
        dlr_snap_edges(&from->x0, &from->x1);
        dlr_snap_edges(&from->y0, &from->y1);
        shape->x0 += from->x0 - was.x0;
        shape->x1 += from->x1 - was.x1;
        shape->y0 += from->y0 - was.y0;
        shape->y1 += from->y1 - was.y1;
    }
    plain = !m->shadow_inset && dlr_rrect_is_square(shape) &&
            fmin(shape->x1 - shape->x0, shape->y1 - shape->y0) >= 6.0 * sigma + 3.0;
    /* Chrome 159 blurs a mask that stands on whole pixels: a plain shape's edges are the nearest, another's the pixels it
       touches. A hard edge stands where it is, and so does an inset shadow's opening. */
    if (sigma > 0.0 && !m->shadow_inset) {
        shape->x0 = plain ? floor(shape->x0 + 0.5) : floor(shape->x0);
        shape->y0 = plain ? floor(shape->y0 + 0.5) : floor(shape->y0);
        shape->x1 = plain ? floor(shape->x1 + 0.5) : ceil(shape->x1);
        shape->y1 = plain ? floor(shape->y1 + 0.5) : ceil(shape->y1);
    }
    paint.shape = *shape;
    paint.blur = dlr_blur_of(sigma, plain);
    out = dlr_blur_extent(&paint.blur) + 1.0;
    raster_path_init(&p);
    if (m->shadow_inset) {
        dlr_rrect_contour(&p, &area);
    } else {
        raster_path_rect(&p, area.x0 - out, area.y0 - out, area.x1 - area.x0 + 2.0 * out, area.y1 - area.y0 + 2.0 * out);
        dlr_rrect_contour(&p, &box);
    }
    raster_edges_init(&e);
    raster_path_flatten(&p, RASTER_FLATTEN_TOLERANCE_PX, &e);
    /* Even-odd cuts the border box out of the shadow's reach; where it stands beyond that reach the shadow is nothing. */
    nspans = raster_fill(&e, RASTER_FILL_EVENODD, surface->x, surface->y, surface->width, surface->height, dlr_shadow_span,
                         &paint);
    DCHECKF(nspans == paint.spans, "a shadow's fill emitted %zu runs and the sampler received %zu", nspans, paint.spans);
    raster_edges_free(&e);
    raster_path_free(&p);
    free(paint.run);
    count->spans += paint.spans;
    count->pixels += paint.pixels;
}

/* One surface mark's sampler: the child's picture placed with its pixel (0, 0) on device pixel (ox, oy). */
typedef struct {
    const RasterSurface *pic;
    RasterSurface *surface;
    int ox, oy;
    size_t spans, pixels;
} DlrSurfacePaint;

static void dlr_surface_span(void *user, int y, int x, int len, double coverage)
{
    DlrSurfacePaint *p = (DlrSurfacePaint *)user;
    const RasterSurface *s = p->surface, *pic = p->pic;
    int py = y - p->oy;

    CHECKF(y >= s->y && y - s->y < s->height && x >= s->x && len >= 1 && x - s->x <= s->width - len,
           "a surface span outside the surface it is composited into: row %d, columns %d..%d of a %dx%d surface "
           "at (%d, %d)", y, x, x + len - 1, s->width, s->height, s->x, s->y);
    DCHECKF(coverage > 0.0 && coverage <= 1.0, "a surface span of coverage %g", coverage);
    p->spans++;
    if (s->px == NULL || py < 0 || py >= pic->height) return;
    for (int i = 0; i < len; i++) {
        int px = x + i - p->ox;

        if (px < 0 || px >= pic->width) continue;
        dlr_over(raster_surface_at(s, x + i, y), raster_surface_at(pic, px, py), coverage);
        p->pixels++;
    }
}

/* Whether surface mark `m`'s child navigable has an active document another instance paints. */
static bool dlr_surface_foreign(const DisplaySurfaceSource *src, const DisplayMark *m)
{
    uint32_t doc = src->document(src, m->surface);

    return doc != 0 && src->foreign(src, doc);
}

/* An embedded surface (HTML §15.4.1 "Embedded content"'s iframe): the child navigable's picture, its origin on
   the device pixel nearest the content box's corner, as Blink snaps a frame's paint offset, clipped to the
   content box's curve (css-backgrounds-3 §4.3 "Corner Clipping": replaced content clips to the content edge). */
static void dlr_surface(const DisplayMark *m, double s, const DisplaySurfaceSource *src, RasterSurface *surface,
                        DisplayListRasterCount *count)
{
    DlrRRect b = dlr_mark_rrect(m, s);
    DlrSurfacePaint paint;
    RasterSurface pic;
    RasterPath p;
    RasterEdges e;
    size_t nspans;

    uint32_t doc;

    DCHECKF(src != NULL, "display mark for child navigable %u embeds a surface in a list rasterized with no "
                         "surface source; rasterize it through display_list_raster_embedding", m->surface);
    if (src == NULL || !(b.x1 > b.x0) || !(b.y1 > b.y0)) return;
    doc = src->document(src, m->surface);
    if (doc == 0) return;
    if (!src->picture(src, doc, s, &pic)) {
        raster_surface_free(&pic);
        return;
    }
    DCHECKF(pic.x == 0 && pic.y == 0, "child document %u's picture lies at (%d, %d), not the device origin",
            doc, pic.x, pic.y);
    paint = (DlrSurfacePaint){ &pic, surface, (int)lround(b.x0), (int)lround(b.y0), 0, 0 };
    raster_path_init(&p);
    dlr_rrect_contour(&p, &b);
    raster_edges_init(&e);
    raster_path_flatten(&p, RASTER_FLATTEN_TOLERANCE_PX, &e);
    nspans = raster_fill(&e, RASTER_FILL_NONZERO, surface->x, surface->y, surface->width, surface->height,
                         dlr_surface_span, &paint);
    DCHECKF(nspans == paint.spans, "a surface fill emitted %zu runs and the sampler received %zu", nspans,
            paint.spans);
    raster_edges_free(&e);
    raster_path_free(&p);
    raster_surface_free(&pic);
    count->spans += paint.spans;
    count->pixels += paint.pixels;
}

/* Whether device box `b` (x0, y0, x1, y1), clipped to `target`, lies on `layer`. */
static bool dlr_ink_within(const double b[4], const RasterSurface *target, const RasterSurface *layer)
{
    double x0 = fmax(floor(b[0]), (double)target->x), y0 = fmax(floor(b[1]), (double)target->y);
    double x1 = fmin(ceil(b[2]), (double)target->x + target->width);
    double y1 = fmin(ceil(b[3]), (double)target->y + target->height);

    if (!(x1 > x0 && y1 > y0)) return true;
    return x0 >= (double)layer->x && y0 >= (double)layer->y && x1 <= (double)layer->x + layer->width &&
           y1 <= (double)layer->y + layer->height;
}

/* The pixels by which a group's surface overhangs its device bounds: the fill reads one column left of its ink,
   and a glyph outline drawn at device scale can differ from its CSS-pixel bound times the scale in the last
   bits. With it, every pixel the group holds has the coverage an unbounded surface would give it. */
#define DLR_GROUP_MARGIN_PX 2.0

/* `g` cut to the pixels `under` has. */
static void dlr_crop(RasterSurface *g, const RasterSurface *under)
{
    const int x0 = g->x > under->x ? g->x : under->x, y0 = g->y > under->y ? g->y : under->y;
    const int x1 = g->x + g->width < under->x + under->width ? g->x + g->width : under->x + under->width;
    const int y1 = g->y + g->height < under->y + under->height ? g->y + g->height : under->y + under->height;
    RasterSurface out;

    if (x0 == g->x && y0 == g->y && x1 == g->x + g->width && y1 == g->y + g->height) return;
    raster_surface_init_at(&out, x0, y0, x1 > x0 ? x1 - x0 : 0, y1 > y0 ? y1 - y0 : 0);
    for (int y = out.y; y < out.y + out.height && out.width > 0; y++)
        memcpy(raster_surface_at(&out, out.x, y), raster_surface_at(g, out.x, y), (size_t)out.width * 4);
    raster_surface_free(g);
    *g = out;
}

/* Puts a closed group's image onto the one it is painted into. An opacity is an 8-bit alpha, rounded: Chrome 155.0.8059.84
   composites a 0.5 group of black over white at 127 and a 0.3 one at 178, 255 - round(255 x opacity).
   Named residual. Not covered: a same-origin iframe's group, which Chrome composites one step darker than a div's at the same
   opacity, and the mask of a group the zone blends (`layered`), whose pictures are cut apart at a frame of another process.
   Next diff builds: a layer kind that holds a mask. Absence shows as: a masked box around a cross-origin iframe painted whole. */
static void dlr_group_put(RasterSurface *under, RasterSurface *group, const DisplayMark *m, bool layered)
{
    static const RasterAlphaOp OP[] = { [DISPLAY_GROUP_MASK] = RASTER_ALPHA_INTERSECT, [DISPLAY_GROUP_MASK_ADD] = RASTER_ALPHA_ADD,
                                        [DISPLAY_GROUP_MASK_SUBTRACT] = RASTER_ALPHA_SUBTRACT,
                                        [DISPLAY_GROUP_MASK_INTERSECT] = RASTER_ALPHA_INTERSECT,
                                        [DISPLAY_GROUP_MASK_EXCLUDE] = RASTER_ALPHA_EXCLUDE };

    if (m->group_luminance) raster_surface_luminance_to_alpha(group);
    if (m->group_op == DISPLAY_GROUP_OVER && m->blend != COMPOSITE_SOURCE_OVER)
        filter_surface_blend(under, group, (CompositeOperator)m->blend, m->opacity);
    else if (m->group_op == DISPLAY_GROUP_OVER) raster_surface_composite(under, group, floor(m->opacity * 255.0 + 0.5) / 255.0);
    else if (!layered) raster_surface_combine_alpha(under, group, OP[m->group_op]);
}

/* A group's offscreen image, as Skia's saveLayer bounds a layer by its bounds intersected with the clip: the union `b` of the
   group's visual rects, within `target`, so memory scales with what the group holds rather than with the target. A group
   holding the canvas covers `target`. */
static void dlr_group_surface(const DisplayList *dl, const DisplayMark *m, double s, const DisplayGroupBounds *b,
                              const RasterSurface *target, RasterSurface *out)
{
    const double reach = m->effect_n > 0 ? ceil(filter_surface_outset(dl->effect + m->effect, m->effect_n) * s) : 0.0;
    double x0, y0, x1, y1;

    if (b->unbounded) {
        raster_surface_init_at(out, target->x, target->y, target->width, target->height);
        return;
    }
    /* A filtered group holds the ink outside the target that its effects bring in (dlr_crop then cuts it). */
    x0 = fmax(floor(b->rect[0] * s) - DLR_GROUP_MARGIN_PX, (double)target->x - reach);
    y0 = fmax(floor(b->rect[1] * s) - DLR_GROUP_MARGIN_PX, (double)target->y - reach);
    x1 = fmin(ceil(b->rect[2] * s) + DLR_GROUP_MARGIN_PX, (double)target->x + target->width + reach);
    y1 = fmin(ceil(b->rect[3] * s) + DLR_GROUP_MARGIN_PX, (double)target->y + target->height + reach);
    if (!b->any || !(x1 > x0 && y1 > y0)) {
        raster_surface_init_at(out, target->x, target->y, 0, 0);
        return;
    }
    raster_surface_init_at(out, (int)x0, (int)y0, (int)(x1 - x0), (int)(y1 - y0));
}

/* A plane of a 3D rendering context as it is shown: its image where the context's outermost group is painted, what it is composited
   at, and its depth at a pixel's centre (x, y), z[0] x + z[1] y + z[2]. */
typedef struct {
    RasterSurface image;
    double        opacity, z[3];
} DlrPlane;

/* A surface marks are drawn onto: the picture itself, or an open group's image. Its pixels stand in the coordinates of one place
   at a time (dlr_stand). */
typedef struct {
    const DisplayMark *mark;   /* the GROUP_BEGIN it was opened by, NULL for the picture */
    uint32_t           list;   /* …and the list that is of */
    RasterSurface      image;
    int                at[2];  /* where its corner is where nothing is scrolled on from: in the window, or on the plane it is on */
    int                page[2];   /* added to a place's DisplayStand.page: what a plane drawn at a scale chosen here owes it */
    double             s;      /* the scale its marks are drawn at */
    /* Of a plane, the map from its pixels to those of the surface it is painted onto, and how many points a side each of those
       is sampled at. */
    double             map[9];
    int                grid;
    /* In a 3D rendering context, the target of the context's outermost group, by its place among the open ones, else 0; the map from
       the plane to what that one is painted onto; and of the outermost one itself, the planes shown so far, in painting order. */
    size_t             context;
    PlaneMap           plane;
    DlrPlane          *shown;
    size_t             shown_n, shown_cap;
} DlrTarget;

/* Stands `t` in the coordinates of a place `shift` up and left of the window's, or of its plane's (DisplayStand). */
static void dlr_stand(DlrTarget *t, const int shift[2])
{
    t->image.x = t->at[0] + shift[0];
    t->image.y = t->at[1] + shift[1];
}

/* Whether `m` is a scale by one positive factor alone. */
static bool dlr_scales_evenly(const double m[9])
{
    return m[0] > 0.0 && m[0] == m[4] && m[1] == 0.0 && m[2] == 0.0 && m[3] == 0.0 && m[5] == 0.0 && m[6] == 0.0 && m[7] == 0.0;
}

/* How many pixels of the surface around it a pixel of `r`, a rectangle on the plane `m` maps, is at the most and the least: the
   ratios of its sides' lengths. */
static void dlr_map_scales(const double m[9], const double r[4], double *most, double *least)
{
    double p[4][2], len[4];

    if (m[6] == 0.0 && m[7] == 0.0) {
        const double x = hypot(m[0], m[3]) / m[8], y = hypot(m[1], m[4]) / m[8];

        *most = fmax(x, y);
        *least = fmin(x, y);
        return;
    }
    for (int k = 0; k < 4; k++) {
        const double x = r[k == 1 || k == 2 ? 2 : 0], y = r[k >= 2 ? 3 : 1], w = m[6] * x + m[7] * y + m[8];

        p[k][0] = (m[0] * x + m[1] * y + m[2]) / w;
        p[k][1] = (m[3] * x + m[4] * y + m[5]) / w;
    }
    for (int k = 0; k < 4; k++)
        len[k] = hypot(p[(k + 1) % 4][0] - p[k][0], p[(k + 1) % 4][1] - p[k][1]) / (k % 2 ? r[3] - r[1] : r[2] - r[0]);
    *most = fmax(fmax(len[0], len[2]), fmax(len[1], len[3]));
    *least = fmin(fmin(len[0], len[2]), fmin(len[1], len[3]));
}

/* The most points a side a pixel of a transformed image is sampled at. A picture shrunk further on one axis than the other by
   more than half this is drawn from fewer points than it has pixels there. */
#define DLR_MAP_GRID_MAX 16

/* Opens group mark `m`, painted through `map` (NULL for a group on no plane) onto `target` at `s` pixels to the CSS pixel. A transformed group's image is drawn at the scale
   its map takes it to: under a map that takes whole pixels to whole pixels, a positive scale or a quarter turn with it, at
   that very scale, so its text and edges are drawn as untransformed ones are, and under any other at the whole multiple of `s`
   from twice it, which has the plane's whole pixels whole in the image. */
static void dlr_group_open(const DisplayList *dl, const DisplayMark *m, const double *map, double s, const DisplayGroupBounds *b,
                           const RasterSurface *target, DlrTarget *g)
{
    const double *own = b->rect;
    double back[9], shown[4], most, least, area;
    RasterSurface bounds;
    double even;

    memset(g, 0, sizeof *g);
    g->mark = m;
    g->s = s;
    if (map == NULL) {
        dlr_group_surface(dl, m, s, b, target, &g->image);
        return;
    }
    raster_surface_init_at(&g->image, 0, 0, 0, 0);
    if (!b->any || target->width == 0 || target->height == 0) return;
    if (!raster_warp_invert(map, back) || !raster_warp_bounds(map, own, shown)) return;
    dlr_map_scales(map, own, &most, &least);
    if (!(most > 0.0) || !isfinite(most)) return;
    even = display_matrix_even_scale(map);
    g->s = s * (even != 0.0 ? even : ceil(2.0 * most - 1e-6));
    /* A plane seen at a slant is drawn no finer than fills the target twice over. */
    area = (own[2] - own[0]) * (own[3] - own[1]) * g->s * g->s;
    if (map[6] != 0.0 || map[7] != 0.0)
        g->s *= fmin(1.0, sqrt(4.0 * target->width * target->height / area));
    g->grid = even != 0.0 ? 1 : (int)fmin(ceil(2.0 * most / fmax(least, 1e-9)), DLR_MAP_GRID_MAX);
    for (int k = 0; k < 9; k++) g->map[k] = map[k] * (k < 6 ? s : 1.0) / (k % 3 < 2 ? g->s : 1.0);
    /* Of an affine group, only what the target shows is drawn. */
    bounds = *target;
    if (map[6] == 0.0 && map[7] == 0.0) {
        const double seen[4] = { target->x / s, target->y / s, (target->x + target->width) / s, (target->y + target->height) / s };
        double part[4];

        if (!raster_warp_bounds(back, seen, part)) return;
        for (int k = 0; k < 2; k++) {
            part[k] = fmax(part[k], own[k]) * g->s - DLR_GROUP_MARGIN_PX;
            part[k + 2] = fmin(part[k + 2], own[k + 2]) * g->s + DLR_GROUP_MARGIN_PX;
        }
        if (!(part[2] > part[0] && part[3] > part[1])) return;
        bounds.x = (int)floor(part[0]);
        bounds.y = (int)floor(part[1]);
        bounds.width = (int)ceil(part[2]) - bounds.x;
        bounds.height = (int)ceil(part[3]) - bounds.y;
    } else {
        bounds.x = (int)floor(own[0] * g->s - DLR_GROUP_MARGIN_PX);
        bounds.y = (int)floor(own[1] * g->s - DLR_GROUP_MARGIN_PX);
        bounds.width = (int)ceil(own[2] * g->s + DLR_GROUP_MARGIN_PX) - bounds.x;
        bounds.height = (int)ceil(own[3] * g->s + DLR_GROUP_MARGIN_PX) - bounds.y;
    }
    dlr_group_surface(dl, m, g->s, b, &bounds, &g->image);
}

/* `image`, on the plane `map` takes to the pixels of `under`, as `under` shows it. */
static void dlr_map_image(RasterSurface *image, const double map[9], int grid, const RasterSurface *under)
{
    const double r[4] = { image->x, image->y, (double)image->x + image->width, (double)image->y + image->height };
    double b[4], back[9], x0, y0, x1, y1;
    RasterSurface out;

    raster_surface_init_at(&out, under->x, under->y, 0, 0);
    if (image->width > 0 && image->height > 0 && raster_warp_invert(map, back) && raster_warp_bounds(map, r, b)) {
        x0 = fmax(floor(b[0]), under->x);
        y0 = fmax(floor(b[1]), under->y);
        x1 = fmin(ceil(b[2]), (double)under->x + under->width);
        y1 = fmin(ceil(b[3]), (double)under->y + under->height);
        if (x1 > x0 && y1 > y0) {
            raster_surface_init_at(&out, (int)x0, (int)y0, (int)(x1 - x0), (int)(y1 - y0));
            raster_warp(image, back, grid, &out);
        }
    }
    raster_surface_free(image);
    *image = out;
}

/* Copies the pixels of `from` that `to` covers onto `to`; `to` lies within `from`. */
static void dlr_copy_rows(const RasterSurface *from, RasterSurface *to, bool into_from)
{
    DCHECKF(to->x >= from->x && to->y >= from->y && to->x + to->width <= from->x + from->width &&
            to->y + to->height <= from->y + from->height,
            "a %dx%d clip surface at (%d, %d) is not within the %dx%d surface at (%d, %d) it clips", to->width,
            to->height, to->x, to->y, from->width, from->height, from->x, from->y);
    for (int y = to->y; y < to->y + to->height; y++) {
        uint8_t *a = raster_surface_at(from, to->x, y), *b = raster_surface_at(to, to->x, y);

        if (into_from) memcpy(a, b, (size_t)to->width * 4);
        else memcpy(b, a, (size_t)to->width * 4);
    }
}

/* What the clips over a mark leave, in device pixels of the coordinates of the mark's place: a rectangle, and inside it every
   one of the `n` rounded rectangles of those with a curve, innermost first. */
typedef struct {
    const DisplayMover *mover;   /* of the places of the list, where only the clips that move with the mark are its */
    const DisplayList *dl;
    uint32_t  clip, place;   /* whose of `dl` this is, at `s`; 0, 0 of none */
    double    s;
    double    x0, y0, x1, y1;
    DlrRRect *rounded;
    size_t    n, cap;
} DlrClipArea;

/* The innermost clip over `m` that moves apart from it by `mover`, 0 for none. */
static uint32_t dlr_clip_apart(const DisplayList *dl, const DisplayMark *m, const DisplayMover *mover)
{
    uint32_t c = m->clip;

    while (c != 0 && display_mover_moves_with(&mover[dl->clip[c - 1].place], &mover[m->place])) c = dl->clip[c - 1].parent;
    return c;
}

/* Resolves the clips over `m` into `area`, unless it holds them. Each edge is rounded to the nearest device pixel where its
   box stands, so a clip whose left and right offsets are equal shows no pixel (css-masking-1 Appendix A: "care should be taken
   that no pixels remain visible when <left> and <right> have the same value"). */
static void dlr_clip_area(const DisplayList *dl, const DisplayMark *m, double s, const DisplayStand *stand, DlrClipArea *area)
{
    const uint32_t end = area->mover != NULL ? dlr_clip_apart(dl, m, area->mover) : 0;

    if (area->dl == dl && area->clip == m->clip && area->place == m->place && area->s == s) return;
    area->dl = dl;
    area->s = s;
    area->clip = m->clip;
    area->place = m->place;
    area->x0 = area->y0 = -HUGE_VAL;
    area->x1 = area->y1 = HUGE_VAL;
    area->n = 0;
    for (uint32_t c = m->clip; c != end; c = dl->clip[c - 1].parent) {
        const DisplayClip *k = &dl->clip[c - 1];
        const double dx = stand[m->place].shift[0] - stand[k->place].shift[0];
        const double dy = stand[m->place].shift[1] - stand[k->place].shift[1];
        DlrRRect b = dlr_list_rrect(&k->edge, s);
        bool curved = false;

        area->x0 = fmax(area->x0, floor(b.x0 + 0.5) + dx);
        area->y0 = fmax(area->y0, floor(b.y0 + 0.5) + dy);
        area->x1 = fmin(area->x1, floor(b.x1 + 0.5) + dx);
        area->y1 = fmin(area->y1, floor(b.y1 + 0.5) + dy);
        for (int i = 0; i < 4; i++) curved = curved || b.r[i][0] > 0.0;
        if (!curved) continue;
        dlr_snap_edges(&b.x0, &b.x1);
        dlr_snap_edges(&b.y0, &b.y1);
        b.x0 += dx;
        b.x1 += dx;
        b.y0 += dy;
        b.y1 += dy;
        if (area->n == area->cap) {
            area->cap = area->cap ? area->cap * 2 : 4;
            area->rounded = realloc(area->rounded, area->cap * sizeof *area->rounded);
            CHECK(area->rounded != NULL, "out of memory resolving a mark's clips");
        }
        area->rounded[area->n++] = b;
    }
}

/* `area` within `dst`, as x, y, width and height. */
static void dlr_clip_window(const DlrClipArea *area, const RasterSurface *dst, int w[4])
{
    double x0 = fmax(area->x0, (double)dst->x), x1 = fmin(area->x1, (double)dst->x + dst->width);
    double y0 = fmax(area->y0, (double)dst->y), y1 = fmin(area->y1, (double)dst->y + dst->height);

    w[0] = x1 > x0 ? (int)x0 : dst->x;
    w[1] = y1 > y0 ? (int)y0 : dst->y;
    w[2] = x1 > x0 ? (int)(x1 - x0) : 0;
    w[3] = y1 > y0 ? (int)(y1 - y0) : 0;
}

/* Whether the device rectangle from (x0, y0) to (x1, y1) lies inside `b`, which is convex: whether its corners do. */
static bool dlr_rrect_holds(const DlrRRect *b, double x0, double y0, double x1, double y1)
{
    const double p[4][2] = { { x0, y0 }, { x1, y0 }, { x1, y1 }, { x0, y1 } };

    if (x0 < b->x0 || y0 < b->y0 || x1 > b->x1 || y1 > b->y1) return false;
    for (int c = 0; c < 4; c++) {
        double rx = b->r[c][0], ry = b->r[c][1];
        double dx = c == 0 || c == 3 ? b->x0 + rx - p[c][0] : p[c][0] - (b->x1 - rx);
        double dy = c < 2 ? b->y0 + ry - p[c][1] : p[c][1] - (b->y1 - ry);

        if (rx > 0.0 && dx > 0.0 && dy > 0.0 && dx * dx / (rx * rx) + dy * dy / (ry * ry) > 1.0) return false;
    }
    return true;
}

/* The coverage (0 to 1) each pixel of a clip window has of the rounded rectangles over it. */
typedef struct {
    float *v;
    int x, y, w;
} DlrMask;

static void dlr_mask_span(void *user, int y, int x, int len, double coverage)
{
    DlrMask *k = user;

    for (int i = 0; i < len; i++) k->v[(size_t)(y - k->y) * k->w + (x - k->x + i)] = (float)coverage;
}

/* Puts the clip window `clip`, drawn on, back onto `under`, each pixel at its coverage of every rounded rectangle of
   `area` that cuts the window. */
static void dlr_clip_put(const DlrClipArea *area, const RasterSurface *under, RasterSurface *clip)
{
    size_t n = (size_t)clip->width * clip->height;
    DlrMask one = { NULL, clip->x, clip->y, clip->width };
    float *all = NULL;

    for (size_t c = 0; c < area->n; c++) {
        const DlrRRect b = area->rounded[c];
        RasterPath p;
        RasterEdges e;

        if (dlr_rrect_holds(&b, clip->x, clip->y, clip->x + clip->width, clip->y + clip->height)) continue;
        one.v = calloc(n, sizeof *one.v);
        CHECK(one.v != NULL, "out of memory for a rounded clip's coverage");
        raster_path_init(&p);
        dlr_rrect_contour(&p, &b);
        raster_edges_init(&e);
        raster_path_flatten(&p, RASTER_FLATTEN_TOLERANCE_PX, &e);
        raster_fill(&e, RASTER_FILL_NONZERO, clip->x, clip->y, clip->width, clip->height, dlr_mask_span, &one);
        raster_edges_free(&e);
        raster_path_free(&p);
        if (all == NULL) {
            all = one.v;
            continue;
        }
        for (size_t i = 0; i < n; i++) all[i] *= one.v[i];
        free(one.v);
    }
    if (all == NULL) {
        dlr_copy_rows(under, clip, true);
        return;
    }
    for (int y = 0; y < clip->height; y++) {
        uint8_t *u = raster_surface_at(under, clip->x, clip->y + y);
        const uint8_t *k = raster_surface_at(clip, clip->x, clip->y + y);
        const float *a = all + (size_t)y * clip->width;

        for (int i = 0; i < clip->width * 4; i++)
            u[i] = (uint8_t)(u[i] + (k[i] - u[i]) * a[i / 4] + 0.5f);
    }
    free(all);
}

/* A BACKDROP mark: the pixels of `under`, what the open group is painted over, through the mark's effects onto `dst`, the group's
   image, inside the mark's rounded rectangle. */
static void dlr_backdrop(const DisplayList *dl, const DisplayMark *m, double s, const RasterSurface *under, RasterSurface *dst)
{
    DisplayRRect rr;
    RasterSurface image;
    DlrRRect b;
    DlrMask cover;
    RasterPath p;
    RasterEdges e;
    int x0, y0, x1, y1;

    memcpy(rr.rect, m->rect, sizeof rr.rect);
    memcpy(rr.radii, m->radii, sizeof rr.radii);
    b = dlr_list_rrect(&rr, s);
    dlr_snap_edges(&b.x0, &b.x1);
    dlr_snap_edges(&b.y0, &b.y1);
    x0 = (int)fmax(b.x0, under->x);
    y0 = (int)fmax(b.y0, under->y);
    x1 = (int)fmin(b.x1, (double)under->x + under->width);
    y1 = (int)fmin(b.y1, (double)under->y + under->height);
    if (x1 <= x0 || y1 <= y0) return;
    raster_surface_init_at(&image, x0, y0, x1 - x0, y1 - y0);
    dlr_copy_rows(under, &image, false);
    filter_surface_apply(&image, dl->effect + m->effect, m->effect_n, s, true);
    cover = (DlrMask){ calloc((size_t)image.width * image.height, sizeof *cover.v), x0, y0, image.width };
    CHECK(cover.v != NULL, "out of memory for a backdrop's coverage");
    raster_path_init(&p);
    dlr_rrect_contour(&p, &b);
    raster_edges_init(&e);
    raster_path_flatten(&p, RASTER_FLATTEN_TOLERANCE_PX, &e);
    raster_fill(&e, RASTER_FILL_NONZERO, x0, y0, image.width, image.height, dlr_mask_span, &cover);
    raster_edges_free(&e);
    raster_path_free(&p);
    for (size_t i = 0; i < (size_t)image.width * image.height; i++)
        image.px[i * 4 + 3] = raster_surface_quantize(image.px[i * 4 + 3] / 255.0 * cover.v[i]);
    free(cover.v);
    dlr_crop(&image, dst);
    raster_surface_composite(dst, &image, 1.0);
    raster_surface_free(&image);
}

/* Takes the image of `g`, a plane of a 3D rendering context, to what is around the context, `under`, drawn at `s`, as the next of
   the planes `of` shows, and leaves `g` an empty one for the marks that follow. A back face that is hidden is none of them. */
static void dlr_plane_show(DlrTarget *of, DlrTarget *g, const RasterSurface *under, double s)
{
    RasterSurface next;
    DlrPlane p = { .image = g->image, .opacity = floor(g->mark->opacity * 255.0 + 0.5) / 255.0 };

    raster_surface_init_at(&next, g->image.x, g->image.y, g->image.width, g->image.height);
    g->image = next;
    if (p.image.width == 0 || p.image.height == 0 || !plane_map_depth(&g->plane, p.z) ||
        (g->mark->one_sided && plane_map_faces_away(&g->plane))) {
        raster_surface_free(&p.image);
        return;
    }
    dlr_map_image(&p.image, g->map, g->grid, under);
    p.z[2] += (p.z[0] + p.z[1]) * 0.5 / s;
    p.z[0] /= s;
    p.z[1] /= s;
    if (of->shown_n == of->shown_cap) {
        of->shown_cap = of->shown_cap ? of->shown_cap * 2 : 8;
        of->shown = realloc(of->shown, of->shown_cap * sizeof *of->shown);
        CHECK(of->shown != NULL, "out of memory for the planes of a 3D rendering context");
    }
    of->shown[of->shown_n++] = p;
}

static double dlr_plane_depth(const DlrPlane *p, double x, double y) { return p->z[0] * x + p->z[1] * y + p->z[2]; }

/* Whether `a`, painted before `b`, is nearer than it wherever both are (1), nowhere (0), or in a part of that (-1), where the two
   planes cut through each other. */
static int dlr_plane_nearer(const DlrPlane *a, const DlrPlane *b)
{
    const double x0 = fmax(a->image.x, b->image.x), x1 = fmin(a->image.x + a->image.width, b->image.x + b->image.width) - 1.0;
    const double y0 = fmax(a->image.y, b->image.y), y1 = fmin(a->image.y + a->image.height, b->image.y + b->image.height) - 1.0;
    int over = 0, under = 0;

    if (x1 < x0 || y1 < y0) return 0;
    for (int k = 0; k < 4; k++) {
        const double x = k & 1 ? x1 : x0, y = k & 2 ? y1 : y0;
        const double d = dlr_plane_depth(a, x, y) - dlr_plane_depth(b, x, y);

        if (d > PLANE_DEPTH_EPSILON) over++;
        else if (d < -PLANE_DEPTH_EPSILON) under++;
    }
    return over == 0 ? 0 : under == 0 ? 1 : -1;
}

/* An order of the planes, farthest first, that holds over all of each: the first of those left that is nearer than none of the
   others. False where there is none, since two planes cut through each other or several are each in front of the next. */
static bool dlr_planes_order(const DlrPlane *v, size_t n, size_t *order)
{
    for (size_t i = 0; i < n; i++) order[i] = i;
    for (size_t done = 0; done < n; done++) {
        size_t at = done;

        for (; at < n; at++) {
            bool last = true;

            for (size_t k = done; k < n && last; k++) {
                const size_t a = order[at], b = order[k];

                if (a == b) continue;
                last = a < b ? dlr_plane_nearer(&v[a], &v[b]) == 0 : dlr_plane_nearer(&v[b], &v[a]) == 1;
                /* Planes that share no pixel are in any order. */
                if (!last && (v[a].image.x >= v[b].image.x + v[b].image.width || v[b].image.x >= v[a].image.x + v[a].image.width ||
                              v[a].image.y >= v[b].image.y + v[b].image.height || v[b].image.y >= v[a].image.y + v[a].image.height))
                    last = true;
            }
            if (last) break;
        }
        if (at == n) return false;
        for (size_t first = order[at]; at > done; at--) order[at] = order[at - 1], order[at - 1] = first;
    }
    return true;
}

/* css-transforms-2 §4.1.2 "3D Rendering Contexts"' planes of `g` onto one image, its own, the farther before the nearer.
   Chromium's BspTree cuts the planes that cross into parts and orders those; here each pixel orders the planes over it, so a line
   two planes cross in has no edge pixels of both.
   Named residual. Not covered: `mix-blend-mode` of a plane, which is composited over those behind it. Next diff builds: the blend of
   such a plane with the planes already composited. Absence shows as: a `multiply` face of a cube drawn opaque. */
static void dlr_planes_compose(DlrTarget *g)
{
    const size_t n = g->shown_n;
    size_t *order = malloc((n ? n : 1) * sizeof *order);
    int x0 = 0, y0 = 0, x1 = 0, y1 = 0;
    RasterSurface out;

    CHECK(order != NULL, "out of memory ordering the planes of a 3D rendering context");
    for (size_t i = 0; i < n; i++) {
        const RasterSurface *s = &g->shown[i].image;

        x0 = i == 0 || s->x < x0 ? s->x : x0;
        y0 = i == 0 || s->y < y0 ? s->y : y0;
        x1 = i == 0 || s->x + s->width > x1 ? s->x + s->width : x1;
        y1 = i == 0 || s->y + s->height > y1 ? s->y + s->height : y1;
    }
    raster_surface_init_at(&out, x0, y0, x1 - x0, y1 - y0);
    if (dlr_planes_order(g->shown, n, order)) {
        for (size_t i = 0; i < n; i++) raster_surface_composite(&out, &g->shown[order[i]].image, g->shown[order[i]].opacity);
    } else {
        for (int y = out.y; y < out.y + out.height; y++)
            for (int x = out.x; x < out.x + out.width; x++) {
                size_t over = 0;

                for (size_t i = 0; i < n; i++) {
                    const RasterSurface *s = &g->shown[i].image;
                    const double z = dlr_plane_depth(&g->shown[i], x, y);
                    size_t at = over;

                    if (x < s->x || y < s->y || x >= s->x + s->width || y >= s->y + s->height || raster_surface_at(s, x, y)[3] == 0)
                        continue;
                    for (; at > 0 && dlr_plane_depth(&g->shown[order[at - 1]], x, y) > z + PLANE_DEPTH_EPSILON; at--) order[at] = order[at - 1];
                    order[at] = i;
                    over++;
                }
                for (size_t i = 0; i < over; i++) {
                    const DlrPlane *p = &g->shown[order[i]];
                    const RasterSurface one = { .px = raster_surface_at(&p->image, x, y), .x = x, .y = y, .width = 1, .height = 1 };

                    raster_surface_composite(&out, &one, p->opacity);
                }
            }
    }
    for (size_t i = 0; i < n; i++) raster_surface_free(&g->shown[i].image);
    free(g->shown);
    g->shown = NULL;
    g->shown_n = g->shown_cap = 0;
    free(order);
    raster_surface_free(&g->image);
    g->image = out;
}

/* Closes `g`, which stands in the place of its marks: its image through its effects and its map, or its 3D rendering context's
   planes, and what its mark's clip leaves of it, onto `under`, drawn at `s`. */
static void dlr_group_close(const DisplayList *dl, double s, const DisplayStand *stand, RasterSurface *under, DlrTarget *g,
                            DlrClipArea *area, bool layered)
{
    const DisplayMark *m = g->mark;
    RasterSurface clip;
    int w[4];

    if (m->effect_n > 0) {
        filter_surface_apply(&g->image, dl->effect + m->effect, m->effect_n, g->s, false);
        if (m->plane == 0) dlr_crop(&g->image, under);
    }
    if (g->context != 0) {
        dlr_plane_show(g, g, under, s);
        dlr_planes_compose(g);
    } else if (m->plane != 0) {
        if (m->one_sided && plane_map_faces_away(&g->plane)) {
            raster_surface_free(&g->image);
            return;
        }
        dlr_map_image(&g->image, g->map, g->grid, under);
    }
    if (m->clip == 0) {
        dlr_group_put(under, &g->image, m, layered);
        raster_surface_free(&g->image);
        return;
    }
    dlr_clip_area(dl, m, s, stand, area);
    dlr_clip_window(area, under, w);
    if (w[2] > 0 && w[3] > 0) {
        raster_surface_init_at(&clip, w[0], w[1], w[2], w[3]);
        dlr_copy_rows(under, &clip, false);
        dlr_crop(&g->image, &clip);
        dlr_group_put(&clip, &g->image, m, layered);
        dlr_clip_put(area, under, &clip);
        raster_surface_free(&clip);
    }
    raster_surface_free(&g->image);
}

/* A backdrop inside transformed group `g`: what `under` shows where the mark's rectangle is, laid back on the group's plane. */
static void dlr_backdrop_mapped(const DisplayList *dl, const DisplayMark *m, const RasterSurface *under, DlrTarget *g)
{
    const double x0 = fmax(floor(m->rect[0].px * g->s), g->image.x), y0 = fmax(floor(m->rect[1].px * g->s), g->image.y);
    const double x1 = fmin(ceil((m->rect[0].px + m->rect[2].px) * g->s), (double)g->image.x + g->image.width);
    const double y1 = fmin(ceil((m->rect[1].px + m->rect[3].px) * g->s), (double)g->image.y + g->image.height);
    RasterSurface laid;

    if (!(x1 > x0 && y1 > y0)) return;
    raster_surface_init_at(&laid, (int)x0, (int)y0, (int)(x1 - x0), (int)(y1 - y0));
    raster_warp(under, g->map, 1, &laid);
    dlr_backdrop(dl, m, g->s, &laid, &g->image);
    raster_surface_free(&laid);
}

/* Narrows the clip window `w` to the pixels mark `m` may ink, with a group's margin around its visual rect. False where
   `area` cuts nothing off the mark, which then draws unclipped. */
static bool dlr_clip_ink(const DisplayMark *m, double s, const DlrClipArea *area, const RasterSurface *dst, int w[4])
{
    double r[4], x0, y0, x1, y1;
    CssEnvSet env;
    bool unbounded;

    if (!display_mark_visual_rect(m, r, &env, &unbounded)) {
        DCHECK(!unbounded, "a clip was laid on the canvas's mark, which no box's clip cuts");
        w[2] = w[3] = 0;
        return true;
    }
    x0 = fmax(floor(r[0] * s) - DLR_GROUP_MARGIN_PX, (double)dst->x);
    y0 = fmax(floor(r[1] * s) - DLR_GROUP_MARGIN_PX, (double)dst->y);
    x1 = fmin(ceil(r[2] * s) + DLR_GROUP_MARGIN_PX, (double)dst->x + dst->width);
    y1 = fmin(ceil(r[3] * s) + DLR_GROUP_MARGIN_PX, (double)dst->y + dst->height);
    if (x0 >= w[0] && y0 >= w[1] && x1 <= (double)w[0] + w[2] && y1 <= (double)w[1] + w[3]) {
        bool held = true;

        for (size_t c = 0; c < area->n && held; c++) held = dlr_rrect_holds(&area->rounded[c], x0, y0, x1, y1);
        if (held) return false;
    }
    x0 = fmax(x0, w[0]);
    y0 = fmax(y0, w[1]);
    x1 = fmin(x1, (double)w[0] + w[2]);
    y1 = fmin(y1, (double)w[1] + w[3]);
    w[0] = x1 > x0 ? (int)x0 : w[0];
    w[1] = y1 > y0 ? (int)y0 : w[1];
    w[2] = x1 > x0 ? (int)(x1 - x0) : 0;
    w[3] = y1 > y0 ? (int)(y1 - y0) : 0;
    return true;
}

void display_list_raster(const DisplayList *dl, double device_px_per_css_px, RasterSurface *surface,
                         DisplayListRasterCount *count)
{
    display_list_raster_embedding(&DISPLAY_SEQUENCE_ONE(dl), device_px_per_css_px, NULL, NULL, surface, count);
}

/* Appends `l` to `layers`, which takes what it owns. */
static void dlr_layer_push(DisplayLayers *layers, const DisplayLayer *l)
{
    if (layers->n == layers->cap) {
        size_t cap = layers->cap ? layers->cap * 2 : 4;
        DisplayLayer *v = realloc(layers->v, cap * sizeof *v);

        CHECK(v != NULL, "out of memory growing a paint's layers");
        layers->v = v;
        layers->cap = cap;
    }
    layers->v[layers->n++] = *l;
}

/* What a layer is of: what its marks move with, and the innermost clip over them that moves apart from them, of `dl`, 0 for
   none. */
typedef struct {
    const DisplayMover *mover;
    const DisplayList  *dl;
    uint32_t            list, clip;
} DlrLayerOf;

/* What a walk that cuts its layers by what the marks move with is of: the window's size, what is drawn past its edges, and each
   list's movers and stands. */
typedef struct {
    int             width, height, above, below;
    double          s;
    DisplayMover  **mover;
    DisplayStand  **stand;
    DlrLayerOf      now;   /* of the picture being drawn: the first's, then the last's */
    bool            refused;   /* there was no room for the rest of it: the walk stopped, and nothing drawn stands */
} DlrAhead;

/* Whether there is room for `areas` images of `width` by `height`, so what is drawn ahead of the window is given up where memory
   runs short and never the page. Asked before each mark and each layer: of the images a mark is drawn through, and of the next
   layer.
   Named residual. Not covered: a mark whose filters hold more images of its group's size at once than asked for. Next diff
   builds: the refusal answered by raster_surface_init_at to its caller. Absence shows as: a page lost inside qjs_paint_ahead. */
static bool dlr_ahead_room(DlrAhead *a, int width, int height, size_t areas)
{
    void *p;

    if (width <= 0 || height <= 0) return true;
    p = lexbor_malloc((size_t)width * 4 * areas * (size_t)height);
    a->refused = p == NULL;
    lexbor_free(p);
    return !a->refused;
}

/* Of mark `m`, which `w` answered last. A group that is not itself clipped is of the clip over what it holds. */
static DlrLayerOf dlr_layer_of(const DlrAhead *a, const DisplayMark *m, const DisplaySequenceWalk *w)
{
    DlrLayerOf of = { &a->mover[w->list][m->place], w->dl, w->list, dlr_clip_apart(w->dl, m, a->mover[w->list]) };
    DisplaySequenceWalk in = *w;

    while (m->kind == DISPLAY_MARK_GROUP_BEGIN && of.clip == 0 && (m = display_sequence_next(&in)) != NULL)
        of = (DlrLayerOf){ of.mover, in.dl, in.list, dlr_clip_apart(in.dl, m, a->mover[in.list]) };
    return of;
}

static bool dlr_layer_is(const DlrLayerOf *a, const DlrLayerOf *b)
{
    return display_mover_moves_with(a->mover, b->mover) && a->clip == b->clip && (a->clip == 0 || a->list == b->list);
}

/* Has layer `l`, the picture or the surface being drawn, move as `a->now` does, inside the clips that move apart from it. */
static void dlr_layer_moves(const DlrAhead *a, DisplayLayer *l)
{
    const DisplayMover *mover = a->mover[a->now.list];

    l->mover = *a->now.mover;
    for (uint32_t c = a->now.clip; c != 0; c = a->now.dl->clip[c - 1].parent) {
        const DisplayClip *k = &a->now.dl->clip[c - 1];
        const int *shift = a->stand[a->now.list][k->place].shift;
        const DlrRRect b = dlr_list_rrect(&k->edge, a->s);
        const double r[4] = { floor(b.x0 + 0.5) - shift[0], floor(b.y0 + 0.5) - shift[1], floor(b.x1 + 0.5) - shift[0],
                              floor(b.y1 + 0.5) - shift[1] };
        DisplayLayerClip *last = l->apart_n > 0 ? &l->apart[l->apart_n - 1] : NULL;

        if (last == NULL || !display_mover_moves_with(&last->mover, &mover[k->place])) {
            l->apart = realloc(l->apart, (l->apart_n + 1) * sizeof *l->apart);
            CHECK(l->apart != NULL, "out of memory for the clips over a layer");
            last = &l->apart[l->apart_n++];
            *last = (DisplayLayerClip){ mover[k->place], { -HUGE_VAL, -HUGE_VAL, HUGE_VAL, HUGE_VAL } };
        }
        for (int i = 0; i < 4; i++) last->rect[i] = i < 2 ? fmax(last->rect[i], r[i]) : fmin(last->rect[i], r[i]);
    }
}

/* Ends the picture `seg` holds as a layer, which moves as `ahead` says where it is given, and starts the next one over the same
   area. */
static void dlr_cut(DisplayLayers *layers, RasterSurface *seg, const DlrAhead *ahead)
{
    DisplayLayer l;

    memset(&l, 0, sizeof l);
    l.kind = DISPLAY_LAYER_PICTURE;
    l.picture = *seg;
    if (ahead != NULL) dlr_layer_moves(ahead, &l);
    dlr_layer_push(layers, &l);
    raster_surface_init_at(seg, l.picture.x, l.picture.y, l.picture.width, l.picture.height);
}

/* An open group: its mark's number in the whole, the mark and its list. */
typedef struct { size_t i; const DisplayMark *mark; const DisplayList *dl; } DlrOpen;

/* Whether every one of the `depth` groups `open` names is one a layer can stand for. */
static bool dlr_layers_reach(const DlrOpen *open, size_t depth)
{
    for (size_t k = 0; k < depth; k++) {
        const double *map = display_list_group_map(open[k].dl, open[k].mark);

        if (map != NULL && !dlr_scales_evenly(map)) return false;
    }
    return true;
}

/* Which GROUP_BEGIN marks of `seq` hold a foreign surface, at any depth (owned, a flag for each mark). A group holding a
   promoted group holds that group's foreign surface, so no promoted group lies inside an offscreen one.
   Named residual. Not covered: a foreign surface under a transform other than an even scale, which no promoted group has a
   layer for, and the clip of a transformed promoted group. Next diff builds: a matrix and a clip on DISPLAY_LAYER_GROUP_BEGIN,
   which the zone composes. Absence shows as: a rotated frame of another site painting nothing. */
static uint8_t *dlr_promoted_groups(const DisplaySequence *seq, const DisplaySurfaceSource *src)
{
    const size_t n = display_sequence_marks(seq);
    uint8_t *promoted = calloc(n ? n : 1, 1);
    DlrOpen *open = NULL;
    size_t depth = 0, cap = 0;
    DisplaySequenceWalk w = { .seq = seq };

    CHECK(promoted != NULL, "out of memory marking a paint's layer groups");
    for (const DisplayMark *m; (m = display_sequence_next(&w)) != NULL;) {
        if (m->kind == DISPLAY_MARK_GROUP_BEGIN) {
            if (depth == cap) {
                cap = cap ? cap * 2 : 8;
                open = realloc(open, cap * sizeof *open);
                CHECK(open != NULL, "out of memory marking a paint's layer groups");
            }
            open[depth++] = (DlrOpen){ w.i, m, w.dl };
        } else if (m->kind == DISPLAY_MARK_GROUP_END && depth > 0) {
            depth--;
        } else if (m->kind == DISPLAY_MARK_SURFACE && src != NULL && dlr_surface_foreign(src, m)) {
            for (size_t k = 0; k < depth && dlr_layers_reach(open, depth); k++) promoted[open[k].i] = 1;
        }
    }
    free(open);
    return promoted;
}

/* A foreign surface's layer: where its picture lands and what clips it, in device pixels, naming the child
   navigable's active document, which the zone composes. `window` is the area the mark's clips, `area`, leave
   it, NULL where nothing cuts it, and `shift` how far up and left of its coordinates the mark is drawn.
   A layer has one rounded rectangle, which is the innermost rounded clip where the frame fills it, else the frame's own
   content box. Named residual. Not covered: a curve at another rectangle than the layer's. Next diff builds: a layer
   clip that is a list of rounded rectangles. Its absence shows as a frame's corners square inside a larger rounded box,
   or rounded where a scroll box cuts them. */
static void dlr_foreign_surface(const DisplayMark *m, double s, const int shift[2],
                                const DlrClipArea *area, const RasterSurface *window,
                                const DisplaySurfaceSource *src, const DlrAhead *ahead, DisplayLayers *layers)
{
    DlrRRect b = dlr_mark_rrect(m, s);
    DisplayLayer l;

    memset(&l, 0, sizeof l);
    l.kind = DISPLAY_LAYER_SURFACE;
    l.doc = src->document(src, m->surface);
    DCHECKF(l.doc != 0, "foreign surface mark for child navigable %u has no active document", m->surface);
    l.ox = (int)lround(b.x0);
    l.oy = (int)lround(b.y0);
    l.clip[0] = b.x0;
    l.clip[1] = b.y0;
    l.clip[2] = b.x1;
    l.clip[3] = b.y1;
    if (window != NULL) {
        l.clip[0] = fmax(l.clip[0], (double)window->x);
        l.clip[1] = fmax(l.clip[1], (double)window->y);
        l.clip[2] = fmin(l.clip[2], (double)window->x + window->width);
        l.clip[3] = fmin(l.clip[3], (double)window->y + window->height);
        if (!(l.clip[2] > l.clip[0] && l.clip[3] > l.clip[1])) return;
    }
    for (size_t c = 0; m->clip != 0 && c < area->n && dlr_rrect_is_square(&b); c++) {
        const DlrRRect r = area->rounded[c];

        if (fabs(r.x0 - l.clip[0]) < 1.0 && fabs(r.y0 - l.clip[1]) < 1.0 && fabs(r.x1 - l.clip[2]) < 1.0 &&
            fabs(r.y1 - l.clip[3]) < 1.0)
            b = r;
    }
    memcpy(l.radii, b.r, sizeof l.radii);
    l.ox -= shift[0];
    l.oy -= shift[1];
    for (int k = 0; k < 4; k++) l.clip[k] -= shift[k & 1];
    if (ahead != NULL) dlr_layer_moves(ahead, &l);
    dlr_layer_push(layers, &l);
}

void display_layers_free(DisplayLayers *layers)
{
    DCHECK(layers != NULL, "no layers were released");
    for (size_t i = 0; i < layers->n; i++) {
        if (layers->v[i].kind == DISPLAY_LAYER_PICTURE) raster_surface_free(&layers->v[i].picture);
        free(layers->v[i].apart);
    }
    free(layers->v);
    memset(layers, 0, sizeof *layers);
}

/* The one walk: onto `surface`, or, where `layers` is given, onto the picture `surface` holds, cut into `layers`
   at each foreign surface and around each group holding one, and as `ahead` says where it is given. */
static void dlr_walk(const DisplaySequence *seq, double device_px_per_css_px, const double (*scroll)[2],
                     const DisplaySurfaceSource *surfaces, RasterSurface *surface, DisplayLayers *layers,
                     DlrAhead *ahead, DisplayListRasterCount *count);

void display_list_raster_embedding(const DisplaySequence *seq, double device_px_per_css_px, const double (*scroll)[2],
                                   const DisplaySurfaceSource *surfaces, RasterSurface *surface,
                                   DisplayListRasterCount *count)
{
    dlr_walk(seq, device_px_per_css_px, scroll, surfaces, surface, NULL, NULL, count);
}

void display_list_raster_layers(const DisplaySequence *seq, double device_px_per_css_px, const double (*scroll)[2],
                                const DisplaySurfaceSource *surfaces, int x, int y, int width, int height,
                                DisplayLayers *layers, DisplayListRasterCount *count)
{
    RasterSurface seg;
    DisplayLayer last;

    DCHECK(layers != NULL && layers->n == 0, "a paint's layers were asked into a sequence already holding some");
    raster_surface_init_at(&seg, x, y, width, height);
    dlr_walk(seq, device_px_per_css_px, scroll, surfaces, &seg, layers, NULL, count);
    memset(&last, 0, sizeof last);
    last.kind = DISPLAY_LAYER_PICTURE;
    last.picture = seg;
    dlr_layer_push(layers, &last);
}

/* The area a layer moving with `mover` is drawn over, onto an empty surface of it. */
static void dlr_ahead_area(const DlrAhead *a, const DisplayMover *mover, RasterSurface *out)
{
    if (mover->kind == DISPLAY_MOVER_STILL || mover->kind == DISPLAY_MOVER_THUMB)
        raster_surface_init_at(out, 0, 0, a->width, a->height);
    else raster_surface_init_at(out, 0, -a->above, a->width, a->above + a->height + a->below);
}

/* The rectangle `m` inks where it stands in the window, inside its clips, in device pixels: of a group, what its image does. False
   for none. */
static bool dlr_seen_rect(const DisplayList *dl, const DisplayMark *m, const DisplayGroupBounds *g, double s,
                          const DisplayStand *stand, DlrClipArea *area, double out[4])
{
    const int *shift = stand[m->place].shift;
    const double *map = g != NULL ? display_list_group_map(dl, m) : NULL;
    double r[4];
    bool unbounded = g != NULL && (g->context ? g->shown_unbounded : g->unbounded);
    CssEnvSet env;

    if (g == NULL ? !display_mark_visual_rect(m, r, &env, &unbounded) : !(g->context ? g->shown_any : g->any) && !unbounded) return false;
    if (g != NULL) memcpy(r, g->context ? g->shown : g->rect, sizeof r);
    if (map != NULL && !g->context && !unbounded) unbounded = !raster_warp_bounds(map, g->rect, r);
    dlr_clip_area(dl, m, s, stand, area);
    out[0] = fmax(unbounded ? -HUGE_VAL : r[0] * s, m->clip ? area->x0 : -HUGE_VAL) - shift[0];
    out[1] = fmax(unbounded ? -HUGE_VAL : r[1] * s, m->clip ? area->y0 : -HUGE_VAL) - shift[1];
    out[2] = fmin(unbounded ? HUGE_VAL : r[2] * s, m->clip ? area->x1 : HUGE_VAL) - shift[0];
    out[3] = fmin(unbounded ? HUGE_VAL : r[3] * s, m->clip ? area->y1 : HUGE_VAL) - shift[1];
    return out[2] > out[0] && out[3] > out[1];
}

static void dlr_hold(DisplayAhead *out, const DisplayHeld *h)
{
    for (size_t i = 0; h->scroller != 0 && i < out->held_n; i++) {
        DisplayHeld *k = &out->held[i];

        if (k->list != h->list || k->scroller != h->scroller || !display_mover_moves_with(&k->mover, &h->mover)) continue;
        for (int c = 0; c < 4; c++) k->rect[c] = c < 2 ? fmin(k->rect[c], h->rect[c]) : fmax(k->rect[c], h->rect[c]);
        return;
    }
    if (out->held_n == out->held_cap) {
        out->held_cap = out->held_cap ? out->held_cap * 2 : 8;
        out->held = realloc(out->held, out->held_cap * sizeof *out->held);
        CHECK(out->held != NULL, "out of memory for what a page holds a wheel over");
    }
    out->held[out->held_n++] = *h;
}

/* Reads the marks of `seq` into `ahead->now` and `out->held`; why layers that move apart cannot stand for them, or NULL. */
static const char *dlr_ahead_survey(const DisplaySequence *seq, double s, DisplayStand *const *stand, const double *scroll_end,
                             const DisplaySurfaceSource *src, DlrAhead *ahead, DisplayAhead *out)
{
    DisplayGroupBounds *bounds = display_sequence_group_bounds(seq, stand);
    DlrLayerOf cur = { 0 }, around = { 0 };
    const DisplayMark *group = NULL;   /* the outermost open group's mark, … */
    const DisplayList *group_dl = NULL;
    uint32_t group_list = 0;
    size_t depth = 0, opened = 0, group_at = 0;
    size_t masks = 0;   /* the depth of the outermost open group whose marks only mask, which no clip is over */
    DisplaySequenceWalk w = { .seq = seq };
    DlrClipArea area = { 0 };
    const char *why = NULL;
    bool cut = false;

    for (const DisplayMark *m; why == NULL && (m = display_sequence_next(&w)) != NULL;) {
        const DlrLayerOf at = dlr_layer_of(ahead, m, &w);
        const DisplayMover *of = at.mover, *by = depth > 0 ? around.mover : of;
        const uint32_t from = seq->list[w.list].scroller_from;
        const bool masking = m->kind == DISPLAY_MARK_GROUP_BEGIN && m->group_op != DISPLAY_GROUP_OVER;
        DisplayHeld h;

        if (m->kind == DISPLAY_MARK_GROUP_END) {
            if (depth-- == masks) masks = 0;
            continue;
        }
        if (m->kind == DISPLAY_MARK_FILL_CANVAS) continue;
        if (of->kind == DISPLAY_MOVER_REPAINTS) why = "ink bound to the scroll position";
        else if (!display_mover_moves_with(of, by)) why = "a group whose marks move apart";
        else if (depth > 0 && (at.clip != 0 || (group->clip == 0 && masks == 0 && !masking)) && !dlr_layer_is(&at, &around))
            why = "a clip in a group that moves apart from it";
        for (uint32_t c = at.clip; why == NULL && c != 0; c = w.dl->clip[c - 1].parent) {
            const DisplayClip *k = &w.dl->clip[c - 1];

            if (display_mover_moves_with(of, &ahead->mover[w.list][k->place])) why = "a clip around one that moves apart from it";
            for (int i = 0; i < 4; i++)
                if (k->edge.radii[i][0].px > 0.0) why = "a rounded clip that moves apart from what it cuts";
        }
        if (depth == 0) {
            cut = cut || (cur.mover != NULL && !dlr_layer_is(&at, &cur));
            if (cur.mover == NULL) ahead->now = at;
            cur = at;
        }
        if (m->kind == DISPLAY_MARK_GROUP_BEGIN) {
            if (depth++ == 0) {
                group = m;
                group_dl = w.dl;
                group_list = w.list;
                group_at = opened;
                around = at;
                if (cut && (masking || m->blend != COMPOSITE_SOURCE_OVER)) why = "a blend over another layer";
            }
            if (masks == 0 && masking) masks = depth;
            opened++;
            continue;
        }
        if (m->kind == DISPLAY_MARK_BACKDROP && cut && depth == 1) why = "a backdrop filter over another layer";
        if (m->kind == DISPLAY_MARK_SURFACE && dlr_surface_foreign(src, m)) {
            if (depth > 0) why = "another instance's child in a group";
            cut = true;
        }
        if (why != NULL) continue;
        if (m->kind != DISPLAY_MARK_SURFACE && (of->scroller == 0 || !(scroll_end[from + of->scroller] > 0.0))) continue;
        area.mover = ahead->mover[depth > 0 ? group_list : w.list];
        h = (DisplayHeld){ *by, w.list, m->kind == DISPLAY_MARK_SURFACE ? 0 : of->scroller, { 0 } };
        if (depth > 0 ? dlr_seen_rect(group_dl, group, &bounds[group_at], s, stand[group_list], &area, h.rect)
                      : dlr_seen_rect(w.dl, m, NULL, s, stand[w.list], &area, h.rect))
            dlr_hold(out, &h);
    }
    free(area.rounded);
    free(bounds);
    return why;
}

/* Cuts `s` to the rows and columns that hold ink, where there is room for the copy. */
static void dlr_trim(DlrAhead *a, RasterSurface *s)
{
    RasterSurface in;
    int x0 = s->width, y0 = -1, x1 = 0, y1 = 0;

    for (int y = 0; y < s->height; y++) {
        const uint8_t *row = raster_surface_at(s, s->x, s->y + y);
        int a = 0, b = s->width;

        while (a < b && row[a * 4 + 3] == 0) a++;
        if (a == b) continue;
        while (row[b * 4 - 1] == 0) b--;
        if (y0 < 0) y0 = y;
        y1 = y + 1;
        x0 = a < x0 ? a : x0;
        x1 = b > x1 ? b : x1;
    }
    if (y0 == 0 && y1 == s->height && x0 == 0 && x1 == s->width) return;
    if (y0 >= 0 && !dlr_ahead_room(a, x1 - x0, y1 - y0, 1)) return;
    raster_surface_init_at(&in, s->x + (y0 < 0 ? 0 : x0), s->y + (y0 < 0 ? 0 : y0), y0 < 0 ? 0 : x1 - x0, y0 < 0 ? 0 : y1 - y0);
    if (y0 >= 0) dlr_copy_rows(s, &in, false);
    raster_surface_free(s);
    *s = in;
}

void display_ahead_free(DisplayAhead *ahead)
{
    display_layers_free(&ahead->layers);
    free(ahead->held);
    memset(ahead, 0, sizeof *ahead);
}

bool display_list_raster_ahead(const DisplaySequence *seq, double device_px_per_css_px, const double (*scroll)[2],
                               const double *scroll_end, const DisplaySurfaceSource *surfaces, int width, int height,
                               int above, int below, DisplayAhead *out, DisplayListRasterCount *count)
{
    static const DisplayMover STILL = { .kind = DISPLAY_MOVER_STILL };
    DlrAhead ahead = { width, height, above, below, device_px_per_css_px, calloc(seq->list_n, sizeof *ahead.mover),
                       calloc(seq->list_n, sizeof *ahead.stand), { &STILL, NULL, 0, 0 }, false };
    const char *why;

    DCHECK(out->layers.n == 0 && out->held_n == 0 && surfaces != NULL,
           "a picture ahead of the window was asked into one that holds layers, or with no source for its surfaces");
    CHECK(ahead.mover != NULL && ahead.stand != NULL, "out of memory for a paint's places");
    for (size_t l = 0; l < seq->list_n; l++) {
        double (*own)[2] = display_list_ref_scroll(&seq->list[l], scroll);

        ahead.mover[l] = display_list_movers(seq->list[l].dl);
        ahead.stand[l] = display_list_stands(seq->list[l].dl, device_px_per_css_px, own);
        free(own);
    }
    why = dlr_ahead_survey(seq, device_px_per_css_px, ahead.stand, scroll_end, surfaces, &ahead, out);
    if (why == NULL && dlr_ahead_room(&ahead, width, above + height + below, 1)) {
        RasterSurface seg;

        dlr_ahead_area(&ahead, ahead.now.mover, &seg);
        dlr_walk(seq, device_px_per_css_px, scroll, surfaces, &seg, &out->layers, &ahead, count);
        if (!ahead.refused && dlr_ahead_room(&ahead, seg.width, seg.height, 1)) dlr_cut(&out->layers, &seg, &ahead);
        raster_surface_free(&seg);
    }
    if (ahead.refused) why = "no room";
    if (why == NULL) {
        size_t kept = 0;

        for (size_t i = 0; i < out->layers.n; i++) {
            DisplayLayer *l = &out->layers.v[i];

            if (l->kind == DISPLAY_LAYER_PICTURE) {
                dlr_trim(&ahead, &l->picture);
                if (l->picture.width == 0) {
                    raster_surface_free(&l->picture);
                    free(l->apart);
                    continue;
                }
            }
            out->layers.v[kept++] = *l;
        }
        out->layers.n = kept;
    } else {
        memset(count, 0, sizeof *count);
        display_ahead_free(out);
        out->why = why;
    }
    for (size_t l = 0; l < seq->list_n; l++) {
        free(ahead.mover[l]);
        free(ahead.stand[l]);
    }
    free(ahead.mover);
    free(ahead.stand);
    return why == NULL;
}

static void dlr_walk(const DisplaySequence *seq, double device_px_per_css_px, const double (*scroll)[2],
                     const DisplaySurfaceSource *surfaces, RasterSurface *surface, DisplayLayers *layers,
                     DlrAhead *ahead, DisplayListRasterCount *count)
{
    /* css-color-4 §3.3's offscreen images, one per open group, innermost last, each bounded by its group's
       bounds within the surface it composites into. A mark draws into the innermost open group, else into the picture;
       the array moves as it grows, so no pointer into it is kept across marks. */
    DlrTarget *t = calloc(4, sizeof *t);   /* `surface`'s pixels, then the open groups' images */
    /* What stands outside each open layer group, outermost first: the scale, and where the picture's corner is. */
    struct { double s; int at[2]; } *layer = NULL;
    size_t depth = 0, cap = 4, layer_depth = 0, layer_cap = 0, opened = 0;
    int at[2] = { surface->x, surface->y };   /* where the picture's corner is in the window */
    DisplayStand **stands = calloc(seq->list_n, sizeof *stands);
    DisplaySequenceWalk walk = { .seq = seq };
    DisplayGroupBounds *bounds;
    DlrClipArea area = { 0 };
    uint8_t *promoted = layers != NULL ? dlr_promoted_groups(seq, surfaces) : NULL;

    DCHECK(surface != NULL, "a display list was rasterized onto no surface");
    DCHECK(count != NULL,
           "a display list was rasterized with nowhere to write what it did. The count is required rather "
           "than optional for core/paint/box_paint.h's reason about its own `offers`: a surface with no ink "
           "on it means the list was empty, or every mark was transparent, or every mark fell outside the "
           "surface — three states that take opposite work and that a caller handed only the bitmap cannot "
           "tell apart");
    DCHECKF(isfinite(device_px_per_css_px) && device_px_per_css_px > 0.0,
            "a display list was rasterized at %g device pixels per CSS pixel — see "
            "`display_list_raster_region_size` for why that operand is this engine's own number",
            device_px_per_css_px);
    count->marks = 0;
    count->spans = 0;
    count->pixels = 0;
    CHECK(t != NULL, "out of memory for a paint's surfaces");
    CHECK(stands != NULL, "out of memory for a paint's places");
    for (size_t l = 0; l < seq->list_n; l++) {
        double (*own)[2] = display_list_ref_scroll(&seq->list[l], scroll);

        stands[l] = display_list_stands(seq->list[l].dl, device_px_per_css_px, own);
        free(own);
    }
    bounds = display_sequence_group_bounds(seq, stands);
    t[0] = (DlrTarget){ .image = *surface, .at = { at[0], at[1] }, .s = device_px_per_css_px };

    for (const DisplayMark *m; (m = display_sequence_next(&walk)) != NULL;) {
        const DisplayList *dl = walk.dl;
        const DisplayStand *stand = stands[walk.list];
        const int *shift = stand[m->place].shift;
        const double s = t[depth].s;
        const int page[2] = { stand[m->place].page[0] + t[depth].page[0], stand[m->place].page[1] + t[depth].page[1] };
        RasterSurface *dst = &t[depth].image, *under = dst, clip;
        bool clipped = false;

        /* A clipped mark is drawn through a copy and two coverages, a group closed through as many images. */
        if (ahead != NULL && !dlr_ahead_room(ahead, t[depth].image.width, t[depth].image.height, 3)) break;
        if (ahead != NULL) {
            DlrLayerOf of = ahead->now;

            area.mover = ahead->mover[walk.list];
            if (depth == 0 && m->kind != DISPLAY_MARK_FILL_CANVAS) of = dlr_layer_of(ahead, m, &walk);
            if (!dlr_layer_is(&of, &ahead->now)) {
                t[0].image.x = at[0];
                t[0].image.y = at[1];
                if (!dlr_ahead_room(ahead, ahead->width, ahead->above + ahead->height + ahead->below, 2)) break;
                dlr_cut(layers, &t[0].image, ahead);
                ahead->now = of;
                raster_surface_free(&t[0].image);
                dlr_ahead_area(ahead, of.mover, &t[0].image);
                memcpy(at, (const int[2]){ t[0].image.x, t[0].image.y }, sizeof at);
                memcpy(t[0].at, at, sizeof at);
            }
        }
        dlr_stand(&t[depth], shift);
        /* A clipped mark draws onto a copy of the pixels inside its clip, which go back once it is drawn: the
           fills compose with exactly the pixels they would meet unclipped, and nothing lands outside. */
        if (m->clip != 0 && m->kind != DISPLAY_MARK_GROUP_BEGIN) {
            int w[4];

            dlr_clip_area(dl, m, s, stand, &area);
            dlr_clip_window(&area, dst, w);
            clipped = dlr_clip_ink(m, s, &area, dst, w);
            if (w[2] == 0 || w[3] == 0) {
                count->marks++;
                continue;
            }
            if (clipped) {
                raster_surface_init_at(&clip, w[0], w[1], w[2], w[3]);
                dlr_copy_rows(dst, &clip, false);
                dst = &clip;
            }
        }
        switch (m->kind) {
        case DISPLAY_MARK_GROUP_BEGIN:
            if (promoted != NULL && promoted[walk.i]) {
                DisplayLayer l;

                DCHECKF(depth == 0, "display mark %zu opens a layer group inside an offscreen one", walk.i);
                t[0].image.x = at[0];
                t[0].image.y = at[1];
                dlr_cut(layers, &t[0].image, ahead);
                memset(&l, 0, sizeof l);
                l.kind = DISPLAY_LAYER_GROUP_BEGIN;
                l.opacity = m->opacity;
                dlr_layer_push(layers, &l);
                if (layer_depth == layer_cap) {
                    layer_cap = layer_cap ? layer_cap * 2 : 4;
                    layer = realloc(layer, layer_cap * sizeof *layer);
                    CHECK(layer != NULL, "out of memory growing the open layer groups");
                }
                layer[layer_depth].s = t[0].s;
                memcpy(layer[layer_depth++].at, t[0].at, sizeof t[0].at);
                /* Its marks are drawn through its map, a scale, which leaves the picture where its own place has it. */
                if (m->plane != 0) {
                    t[0].s *= display_list_group_map(dl, m)[0];
                    for (int k = 0; k < 2; k++) t[0].at[k] += shift[k];
                }
                opened++;
                count->marks++;
                break;
            }
            if (++depth == cap) {
                cap *= 2;
                t = realloc(t, cap * sizeof *t);
                CHECK(t != NULL, "out of memory growing the open paint groups");
            }
            if (t[depth - 1].mark != NULL && t[depth - 1].list == walk.list && display_list_shares_3d(dl, m, t[depth - 1].mark)) {
                DlrTarget *in = &t[depth - 1];
                const size_t of = in->context != 0 ? in->context : depth - 1;
                const PlaneMap map = plane_map_multiply(&in->plane, display_list_plane_map(dl, m));

                in->context = of;
                dlr_stand(&t[of - 1], stand[t[of].mark->place].shift);
                /* What the plane around it holds up to here is behind it where the two coincide. */
                dlr_plane_show(&t[of], in, &t[of - 1].image, t[of - 1].s);
                dlr_group_open(dl, m, map.m, t[of - 1].s, &bounds[opened++], &t[of - 1].image, &t[depth]);
                t[depth].context = of;
                t[depth].plane = map;
            } else {
                dlr_group_open(dl, m, display_list_group_map(dl, m), s, &bounds[opened++], &t[depth - 1].image, &t[depth]);
                if (m->plane != 0) t[depth].plane = *display_list_plane_map(dl, m);
            }
            t[depth].list = walk.list;
            for (int k = 0; k < 2; k++) {
                const DisplayPlace *plane = m->plane != 0 ? &dl->place[m->plane - 1] : NULL;

                t[depth].at[k] = (k == 0 ? t[depth].image.x : t[depth].image.y) - (plane != NULL ? 0 : shift[k]);
                t[depth].page[k] = plane == NULL ? t[depth - 1].page[k]
                                 : stand[m->plane].scale != 0.0 ? 0 : -(int)lround(plane->at[k] * t[depth].s);
            }
            count->marks++;
            break;
        case DISPLAY_MARK_BACKDROP:
            DCHECKF(depth > 0, "display mark %zu is the backdrop of no group", walk.i);
            if (depth == 0) { count->marks++; break; }
            dlr_stand(&t[depth - 1], stands[t[depth].list][t[depth].mark->place].shift);
            if (t[depth].mark->plane != 0) dlr_backdrop_mapped(dl, m, &t[depth - 1].image, &t[depth]);
            else dlr_backdrop(dl, m, s, &t[depth - 1].image, dst);
            under = &t[depth].image;
            count->marks++;
            break;
        case DISPLAY_MARK_GROUP_END:
            if (depth == 0 && layer_depth > 0) {
                DisplayLayer l;

                t[0].image.x = at[0];
                t[0].image.y = at[1];
                dlr_cut(layers, &t[0].image, ahead);
                memset(&l, 0, sizeof l);
                l.kind = DISPLAY_LAYER_GROUP_END;
                dlr_layer_push(layers, &l);
                layer_depth--;
                t[0].s = layer[layer_depth].s;
                memcpy(t[0].at, layer[layer_depth].at, sizeof t[0].at);
                count->marks++;
                break;
            }
            DCHECKF(depth > 0, "display mark %zu closes a paint group none opened", walk.i);
            if (depth == 0) { count->marks++; break; }
            depth--;
            DCHECKF(t[depth + 1].list == walk.list, "display mark %zu closes a group another list opened", walk.i);
            dlr_stand(&t[depth], shift);
            if (t[depth + 1].mark->plane != 0) dlr_stand(&t[depth + 1], stand[t[depth + 1].mark->plane].shift);
            if (t[depth + 1].context != 0 && t[depth + 1].context != depth + 1) {
                DlrTarget *g = &t[depth + 1], *of = &t[g->context];

                if (g->mark->effect_n > 0) filter_surface_apply(&g->image, dl->effect + g->mark->effect, g->mark->effect_n, g->s, false);
                dlr_stand(of - 1, stand[of->mark->place].shift);
                dlr_plane_show(of, g, &of[-1].image, of[-1].s);
                raster_surface_free(&g->image);
                count->marks++;
                break;
            }
            dlr_group_close(dl, t[depth].s, stand, &t[depth].image, &t[depth + 1], &area, depth == 0 && layer_depth > 0);
            count->marks++;
            break;
        /* THE RECTANGLE KIND, WHOSE RECTANGLE IS ITS AREA. */
        case DISPLAY_MARK_FILL_RECT:
            dlr_fill_mark(m, s, dst, count);
            count->marks++;
            break;
        /* THE CANVAS KIND, WHOSE RECTANGLE IS NOT READ AT ALL — display_list_raster.h's own paragraph and
           core/paint/display_list.h's rule: CSS 2.1 §2.3.1 "The canvas" makes the area infinite, so its
           intersection with a finite surface is the whole of that surface whatever region this user agent
           established. */
        case DISPLAY_MARK_FILL_CANVAS:
            dlr_fill_rect((double)dst->x, (double)dst->y, (double)dst->width, (double)dst->height,
                          &m->color, dst, count);
            count->marks++;
            break;
        /* The border kind, up to eight fills and one mark. `marks` counts marks this rasterizer had an arm
           for and processed, which is what the two kinds above already mean by it; a border whose
           sides are all zero-width, or whose styles this component still refuses in a release build, is
           counted here and contributes nothing to `spans` and `pixels`, so the two numbers beside it are
           what say how much of it was drawn. */
        case DISPLAY_MARK_BORDER:
            dlr_border(m, s, dst, count);
            count->marks++;
            break;
        /* THE GLYPH KIND, WHICH IS ONE FILL AND ONE MARK — and which is counted even where it lays nothing,
           for the reason the border arm above states: `marks` counts marks this rasterizer had an arm for and
           PROCESSED, so a U+0020 is a mark here that contributes to neither `spans` nor `pixels`, and those
           two beside it are what say how much of the text was drawn. */
        case DISPLAY_MARK_GLYPH:
            if (depth > 0) dlr_stand(&t[depth - 1], shift);
            dlr_glyph(m, s, dst, depth == 0 || clipped || t[depth].mark->plane != 0 ? NULL : &t[depth - 1].image, count);
            count->marks++;
            break;
        /* THE ONE ARM THAT NEEDS THE LIST AND NOT JUST THE MARK, which is `DisplayImage`'s ownership answer
           arriving at its consumer: the pixels are the LIST's, so the mark's index is resolved against `dl`
           here exactly as a glyph's code point is resolved against the face its mark names in the arm
           above. */
        case DISPLAY_MARK_IMAGE:
            dlr_image(m, dl, s, dst, count);
            count->marks++;
            break;
        case DISPLAY_MARK_PATH:
            dlr_path(m, dl, s, page, dst, count);
            count->marks++;
            break;
        case DISPLAY_MARK_GRADIENT:
            dlr_gradient(m, dl, s, page, dst, count);
            count->marks++;
            break;
        case DISPLAY_MARK_SHADOW:
            dlr_shadow(m, dl, s, dst, count);
            count->marks++;
            break;
        case DISPLAY_MARK_SURFACE:
            /* Named residual. Not covered: a foreign surface in a list rasterized as one picture, which is a
               cross-instance child inside a same-instance child (core/paint/document_paint.c's source rasterizes
               the same-instance child flat). Next diff builds: that child's own layers, placed and clipped by
               its embedding, spliced into the embedder's. Absence shows as: the nested frame's area painting
               nothing. */
            if (surfaces != NULL && dlr_surface_foreign(surfaces, m)) {
                if (layers != NULL && depth == 0) {
                    t[0].image.x = at[0];
                    t[0].image.y = at[1];
                    dlr_cut(layers, &t[0].image, ahead);
                    dlr_stand(&t[0], shift);
                    dlr_foreign_surface(m, s, (const int[2]){ t[0].image.x - at[0], t[0].image.y - at[1] }, &area,
                                        clipped ? &clip : NULL, surfaces, ahead, layers);
                }
            } else {
                dlr_surface(m, s, surfaces, dst, count);
            }
            count->marks++;
            break;
        }
        if (clipped) {
            dlr_clip_put(&area, under, &clip);
            raster_surface_free(&clip);
        }
        /* A KIND OUTSIDE THE VOCABULARY, WHICH THE DOOR ALREADY REFUSED. core/paint/display_list.c asserts
           `dl_kind_is_defined` on every append and display_list.h states that an append is "the ONLY way ink
           enters a list", so a fourth kind is unreachable here and a crash would be a second answer to a
           question that component already owns. THERE IS NO `default:` ABOVE ON PURPOSE: `-Wswitch` is what
           names this site the day one lands, which display_list.h names as the mechanism, and a `default:`
           would take that away. */
    }
    /* EVERY MARK TOOK AN ARM AND EVERY ARM COUNTED ITS MARK — the parts sum to the total, asserted rather
       than described, because the paragraph above each arm ALREADY said so and one arm did not do it.
       MEASURED: the `DISPLAY_MARK_GLYPH` arm was the only one of the five that never raised `marks`, under
       a comment reading "THE GLYPH KIND, WHICH IS ONE FILL AND ONE MARK — and which is counted even where it
       lays nothing". The ink was right and only the tally was wrong, which is why nothing downstream looked
       broken: a document's text composited its spans and its pixels and reported ZERO marks for all of it,
       and core/paint/document_paint.c forwards this number verbatim, so every mark figure ever quoted for a
       painted page was short by its whole glyph count.
       IT IS AN EQUALITY RATHER THAN A PER-ARM CHECK BECAUSE THE PER-ARM CHECK IS THE COMMENT THAT FAILED.
       `display_list_append` is the only door into a list and asserts `dl_kind_is_defined`, so every one of
       `dl->n` marks reaches exactly one arm of the switch above — which makes the count of arms taken a fact
       this function may assert about ITSELF rather than a claim about its caller. A sixth kind added without
       its `marks++` therefore fires HERE, on the first list that carries one, instead of silently reporting a
       smaller number that no reader can tell from a page with less ink on it. */
    DCHECKF((depth == 0 && layer_depth == 0) || (ahead != NULL && ahead->refused), "a display list left %zu paint group(s) and %zu layer group(s) open",
            depth, layer_depth);
    for (; depth > 0; depth--) raster_surface_free(&t[depth].image);
    t[0].image.x = at[0];
    t[0].image.y = at[1];
    *surface = t[0].image;   /* a cut gave its pixels to a layer and took new ones */
    free(promoted);
    free(t);
    for (size_t l = 0; l < seq->list_n; l++) free(stands[l]);
    free(stands);
    free(bounds);
    free(area.rounded);
    free(layer);
    DCHECKF(count->marks == walk.taken || (ahead != NULL && ahead->refused),
            "a display list of %zu mark(s) was rasterized and %zu of them were counted. `marks` is this "
            "rasterizer's count of marks it HAD AN ARM FOR AND PROCESSED, and core/paint/display_list.h "
            "makes an append the only way ink enters a list and asserts the kind at that door — so every "
            "mark here reaches an arm, and a shortfall is an arm that ran without raising the count rather "
            "than a mark this component was not built for. The arm to look at is the one whose kind is "
            "missing from the tally, and the repair is one line at that arm and never a weakening here",
            walk.taken, count->marks);
}
