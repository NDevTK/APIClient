/* The operations recorded on a canvas's bitmap and not painted yet, as Chromium's recorder holds them: HTML §4.12.5.1's
 * painting members append one, and core/canvas/canvas_flush.h paints them where the pixels are read, so a canvas nobody
 * reads costs no pixels.
 *
 * An operation is an immutable record naming the one before it. A canvas holds the newest, so an append is one captured
 * write, and the flows of a fork share every operation recorded before it. A clipping region (§4.12.5.1.13's clip()) is a
 * list of CLIP operations of the same shape, which a drawing state names. */
#ifndef ENGINE_HOST_BROWSER_CORE_CANVAS_CANVAS_OP_H
#define ENGINE_HOST_BROWSER_CORE_CANVAS_CANVAS_OP_H

#include <stdbool.h>
#include <stdint.h>

#include "quickjs.h"
#include "core/graphics/raster_path.h"

typedef enum {
    CANVAS_OP_FILL,     /* the path, in device pixels, in the state's fill style */
    CANVAS_OP_STROKE,   /* the path's stroke in the state's stroke style: the path in the units `m` maps to device pixels */
    CANVAS_OP_CLEAR,    /* clearRect's path to transparent black */
    CANVAS_OP_IMAGE,    /* the `width` by `height` `pixels`' rectangle `src`, as the path in device pixels, `m` mapping the
                           pixels' space to them */
    CANVAS_OP_PUT,      /* putImageData's `width` by `height` straight `pixels` at (x, y), without the state */
    CANVAS_OP_CLIP
} CanvasOpKind;

typedef struct {
    JSValue  prev;        /* the operation before it, or null; owned */
    JSValue  state;       /* the drawing state it was painted under (canvas_state.h), or undefined; owned */
    JSValue  paint;       /* the gradient's or pattern's value in place of the style's colour, or undefined; owned */
    JSValue  pixels;      /* what bitmap_image_pixel_bytes reads and nothing writes, or undefined; owned */
    double  *path;        /* `path_n` elements of core/canvas/canvas_path.h's op stream; owned */
    uint32_t path_n;
    uint32_t count;       /* the operations of the list ending here */
    double   m[6];
    double   src[4];      /* x0, y0, x1, y1 */
    int32_t  x, y, width, height;
    uint8_t  kind;        /* CanvasOpKind */
    uint8_t  rule;        /* RasterFillRule */
    uint8_t  straight;    /* an IMAGE's `pixels` are not premultiplied */
} CanvasOp;

/* The class, once per agent. */
void canvas_op_init(JSContext *ctx);
void canvas_op_free(void);

/* An operation after `prev` (an operation or null). `path`'s elements are taken, leaving it empty; `*out` is the record to
   finish before the object is stored, its values undefined and its matrix the identity. Owned. */
JSValue canvas_op_new(JSContext *ctx, CanvasOpKind kind, JSValueConst prev, RasterPath *path, CanvasOp **out);
/* The record of an operation, borrowed from it, or NULL for null. */
const CanvasOp *canvas_op_of(JSValueConst op);

#endif
