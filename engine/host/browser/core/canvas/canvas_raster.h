/* HTML §4.12.5.1.22 "Drawing model" over rows of a canvas's bitmap: the coverage of a shape, the paint under it, the
 * clipping region and the operator, on premultiplied RGBA bytes. It holds no JS value and rests nowhere; the walk that
 * paints a canvas's recorded operations (core/canvas/canvas_flush.h) calls it a band of rows at a time. */
#ifndef ENGINE_HOST_BROWSER_CORE_CANVAS_CANVAS_RASTER_H
#define ENGINE_HOST_BROWSER_CORE_CANVAS_CANVAS_RASTER_H

#include <stdbool.h>
#include <stdint.h>

#include "core/css/css_color.h"
#include "core/graphics/composite_operator.h"
#include "core/graphics/rasterizer.h"
#include "core/paint/svg_paint_server.h"

/* `width` by `height` premultiplied pixels, borrowed. */
typedef struct { uint8_t *px; int width, height; } CanvasPixels;
/* The device pixels [x0, x1) by [y0, y1), inside the bitmap painted. */
typedef struct { int x0, y0, x1, y1; } CanvasRegion;

typedef enum { CANVAS_PAINT_COLOR, CANVAS_PAINT_GRADIENT, CANVAS_PAINT_IMAGE } CanvasPaintKind;

/* What a shape is filled with. `inverse` maps a device pixel's centre into the gradient's or the image's own space;
   `alpha` is the global alpha, already in `color`. An image is sampled inside `src` (x0, y0, x1, y1 in its pixels), past
   whose edges it repeats, extends its edge pixels (`extend`, drawImage's) or is transparent black. */
typedef struct {
    CanvasPaintKind    kind;
    CompositeSource    color;
    const SvgGradient *gradient;
    CanvasPixels       image;
    double             inverse[6];
    double             src[4];
    double             alpha;
    bool               repeat_x, repeat_y, extend, smooth;
    bool               straight;   /* the image's alpha is not premultiplied */
} CanvasPaint;

/* One shape: closed edges and their rule, the clipping region's coverage (a byte per pixel of the bitmap, or NULL for
   all of it), the paint and the operator. */
typedef struct {
    const RasterEdges *edges;
    RasterFillRule     rule;
    const uint8_t     *clip;
    CanvasPaint        paint;
    CompositeOperator  op;
} CanvasMark;

/* The bytes of `r` of `dst` with `mark` composited onto them. */
void canvas_raster_mark(const CanvasPixels *dst, const CanvasMark *mark, CanvasRegion r);
/* clearRect's: the pixels under the edges to transparent black, a partly covered one in proportion. */
void canvas_raster_clear(const CanvasPixels *dst, const RasterEdges *edges, const uint8_t *clip, CanvasRegion r);
/* The clipping region `prev` (NULL for the whole bitmap, `width` wide) intersected with the shape over `r`'s rows, into
   `mask`; `r` spans the bitmap's width. */
void canvas_raster_clip(uint8_t *mask, int width, const uint8_t *prev, const RasterEdges *edges, RasterFillRule rule,
                        CanvasRegion r);

/* §4.12.5.1.19 "Shadows": a shape's image reduced to its alpha, blurred and composited in the shadow's colour. */
/* The alpha of `mark`'s image over `r`, which may lie outside the bitmap, a byte per pixel into `alpha`, whose rows are
   `r`'s width apart. */
void canvas_raster_alpha(uint8_t *alpha, const CanvasMark *mark, CanvasRegion r);
/* Row or column `line` of the `width` by `height` bytes at `src`, convolved with the `radius` + 1 weights of one half of a
   kernel and written to `dst`; a byte outside is 0. */
void canvas_raster_blur(uint8_t *dst, const uint8_t *src, int width, int height, const float *kernel, int radius,
                        bool vertical, int line);
/* `alpha`, whose pixels are those of `at` (rows `at`'s width apart), in `color` onto the bytes of `r`; an unbounded
   operator composites the whole of `r`. */
void canvas_raster_shadow(const CanvasPixels *dst, const uint8_t *alpha, CanvasRegion at, const CssColor *color,
                          const uint8_t *clip, CompositeOperator op, CanvasRegion r);

#endif
