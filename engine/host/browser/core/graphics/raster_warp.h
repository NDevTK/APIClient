/* A raster surface through a map of its plane: what core/paint/display_list_raster.c draws a transformed box's image with
 * (css-transforms-1 §2 "The Transform Rendering Model", css-transforms-2 §4 "The Transform Rendering Model").
 *
 * A map is a 3x3 matrix row by row, taking the point (x, y) to ((m0 x + m1 y + m2) / w, (m3 x + m4 y + m5) / w) with
 * w = m6 x + m7 y + m8. A point whose w is not above 0 is behind the viewer and is drawn nowhere. */
#ifndef ENGINE_HOST_BROWSER_CORE_GRAPHICS_RASTER_WARP_H
#define ENGINE_HOST_BROWSER_CORE_GRAPHICS_RASTER_WARP_H

#include <stdbool.h>

#include "core/graphics/raster_surface.h"

/* `m`'s inverse into `out`, scaled so that a point `m` takes to (x, y) in front of the viewer comes back with a w above 0.
   False for a singular `m`, which draws nothing. */
bool raster_warp_invert(const double m[9], double out[9]);

/* The box x0, y0, x1, y1 around the image under `m` of the rectangle `r` (x0, y0, x1, y1). False where the rectangle crosses
   the plane w = 0, whose image has no box. */
bool raster_warp_bounds(const double m[9], const double r[4], double out[4]);

/* Writes every pixel of `dst`, which is transparent, with `src` sampled where `to_src` takes it: the mean of `grid` by `grid`
   points of the pixel, each linear between the four nearest pixels of `src` and transparent outside it. */
void raster_warp(const RasterSurface *src, const double to_src[9], int grid, RasterSurface *dst);

#endif
