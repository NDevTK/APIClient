/* A filter list and a blend mode over whole raster surfaces: what core/paint/display_list_raster.c does to a group's image, by
 * core/graphics/filter_effect.h's passes and core/graphics/composite_operator.h's arithmetic. */
#ifndef ENGINE_HOST_BROWSER_CORE_GRAPHICS_FILTER_SURFACE_H
#define ENGINE_HOST_BROWSER_CORE_GRAPHICS_FILTER_SURFACE_H

#include <stdint.h>

#include "core/graphics/composite_operator.h"
#include "core/graphics/filter_effect.h"
#include "core/graphics/raster_surface.h"

/* How far, in the effects' own pixels, the image of `n` effects `e` reaches past what they are applied to. */
double filter_surface_outset(const FilterEffect *e, uint32_t n);

/* `s` through `n` effects `e` in order, whose lengths are `scale` of its pixels each. Outside `s` is transparent black, or for a
   backdrop (`mirror`) its own pixels mirrored at the edge, as Chrome samples one. */
void filter_surface_apply(RasterSurface *s, const FilterEffect *e, uint32_t n, double scale, bool mirror);

/* `src`, which lies within `dst`, blended onto it with `op` at `alpha` (compositing-1 §9 "Advanced compositing features"). */
void filter_surface_blend(RasterSurface *dst, const RasterSurface *src, CompositeOperator op, double alpha);

#endif
