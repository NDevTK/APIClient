/* A path's stroke as edges a nonzero fill paints: SVG 2 §13.5.7 "Computing the shape of the stroke".
 *
 * The stroke shape is computed in the path's own user space and only its vertices are mapped to device pixels,
 * because §13.5.7 defines the shape before any transform: a non-uniform scale widens the stroke unevenly, as it
 * does in every browser. Each subpath (or each dash of one) becomes one closed outline, its left offset
 * forward and its right offset back, with §13.5.5's line join at each path-segment boundary and §13.5.4's cap at
 * each open end; a closed subpath is two outlines, one per side. Every outline winds the same way inside the
 * stroke whatever the path's direction, so the union §13.5.7 asks for is the nonzero fill of all of them. */
#ifndef ENGINE_HOST_BROWSER_CORE_GRAPHICS_RASTER_STROKE_H
#define ENGINE_HOST_BROWSER_CORE_GRAPHICS_RASTER_STROKE_H

#include <stddef.h>

#include "core/graphics/raster_path.h"

/* SVG 2 §13.5.4's `stroke-linecap` values. */
typedef enum {
    RASTER_LINE_CAP_BUTT = 0,
    RASTER_LINE_CAP_ROUND,
    RASTER_LINE_CAP_SQUARE
} RasterLineCap;

/* SVG 2 §13.5.5's `stroke-linejoin` values that Chrome parses; `miter-clip` and `arcs` are invalid there. */
typedef enum {
    RASTER_LINE_JOIN_MITER = 0,
    RASTER_LINE_JOIN_ROUND,
    RASTER_LINE_JOIN_BEVEL
} RasterLineJoin;

/* The stroke properties in user units. `width` is positive and finite; `miter_limit` is at least 1; `dash` holds
   `dash_n` non-negative lengths (§13.5.6's list before its repetition to an even count), and `dash_n` 0 is
   `none`. All of it is computed style, so the stroker asserts it. */
typedef struct {
    double         width;
    RasterLineCap  cap;
    RasterLineJoin join;
    double         miter_limit;
    const double  *dash;
    size_t         dash_n;
    double         dash_offset;
} RasterStroke;

/* Appends to `out` the stroke shape of `p` (in user units) under `s`, its vertices mapped to device pixels by
   the affine matrix `m` (a, b, c, d, e, f: x' = a·x + c·y + e, y' = b·x + d·y + f). Curves and round shapes are
   flattened to `tolerance_px` device pixels. A matrix that collapses the plane strokes nothing. */
void raster_path_stroke(const RasterPath *p, const double m[6], const RasterStroke *s, double tolerance_px,
                        RasterEdges *out);

#endif /* ENGINE_HOST_BROWSER_CORE_GRAPHICS_RASTER_STROKE_H */
