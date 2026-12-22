/* SVG 2 §14 "Paint Servers"' gradients for one painted shape: the `linearGradient` or `radialGradient` a `fill` or
 * `stroke` <url> references, resolved through its `href` templates (§14.1.1) into the shape's user space, and the
 * colour it paints at a point. Blink's LayoutSVGResourceGradient (CollectGradientAttributes) and the Skia gradient
 * shader it builds, under one component, since the display list carries the resolved gradient itself.
 *
 * A gradient's stops are interpolated per channel on unpremultiplied colour (§14.2: "the linear interpolation, per
 * channel, of the color for each stop"; §14.2.4.2: "SVG does not calculate gradients in pre-multiplied space"). */
#ifndef ENGINE_HOST_BROWSER_CORE_PAINT_SVG_PAINT_SERVER_H
#define ENGINE_HOST_BROWSER_CORE_PAINT_SVG_PAINT_SERVER_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include <lexbor/dom/interfaces/element.h>

#include "core/css/css_color.h"

/* §14.2.2.1's `spreadMethod`. */
typedef enum { SVG_SPREAD_PAD = 0, SVG_SPREAD_REFLECT, SVG_SPREAD_REPEAT } SvgSpreadMethod;

/* One stop at its used offset (§14.2.4.3: clamped to [0, 1] and raised to the largest offset before it), its colour
   in sRGB with stop-opacity and the painting property's opacity multiplied into its alpha. */
typedef struct {
    double   offset;
    CssColor color;
} SvgGradientStop;

/* A gradient resolved for one shape. `m` maps gradient coordinates into the shape's user space: the bounding box
   units' matrix (§8.11) where gradientUnits is objectBoundingBox, then gradientTransform. `v` is x1, y1, x2, y2 for
   a linear gradient and cx, cy, r, fx, fy, fr for a radial one, in gradient coordinates; for a conic one, which HTML
   §4.12.5.1.10's createConicGradient makes and SVG has none of, it is the start angle, x and y. `stops` is owned and
   holds at least two; a zeroed struct is no gradient. */
typedef struct {
    bool             radial, conic;
    SvgSpreadMethod  spread;
    double           m[6];
    double           v[6];
    SvgGradientStop *stops;
    uint32_t         nstops;
} SvgGradient;

/* What §13.2's <url> paint resolves to. */
typedef enum {
    SVG_PAINT_SERVER_INVALID = 0,   /* an invalid reference: the fallback paints, or nothing */
    SVG_PAINT_SERVER_NONE,          /* a paint server that paints nothing */
    SVG_PAINT_SERVER_COLOR,         /* a gradient that paints one colour */
    SVG_PAINT_SERVER_GRADIENT
} SvgPaintServerKind;

/* The paint server the `url_len` bytes of `url` reference, for shape `el` whose tight bounding box in user units is
   `bbox` (x0, y0, x1, y1; NULL for a shape that draws nothing), whose nearest viewport is `vw` by `vh` user units,
   painted at `opacity` (fill-opacity or stroke-opacity). COLOR writes `color` (sRGB); GRADIENT writes `out`, which
   the caller frees with svg_gradient_free. */
SvgPaintServerKind svg_paint_server_resolve(lxb_dom_element_t *el, const char *url, size_t url_len,
                                            const double *bbox, double vw, double vh, double opacity,
                                            CssColor *color, SvgGradient *out);

/* The colour `g` paints at gradient coordinates (x, y), in sRGB with unpremultiplied alpha. False where the
   gradient paints nothing there (§14.2.3.2: outside the cone two circles make, or where the start circle covers the
   end circle). */
bool svg_gradient_color_at(const SvgGradient *g, double x, double y, CssColor *out);

/* A deep copy of `g` into `out`, and the release of what `g` owns (leaving it zeroed). */
void svg_gradient_copy(const SvgGradient *g, SvgGradient *out);
void svg_gradient_free(SvgGradient *g);

#endif /* ENGINE_HOST_BROWSER_CORE_PAINT_SVG_PAINT_SERVER_H */
