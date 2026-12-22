/* HTML §4.12.5.1.22 "Drawing model" over the operations recorded on a canvas's bitmap (core/canvas/canvas_op.h): the walk
 * that paints them, the oldest first, onto a copy of the bitmap's pixels, where something reads the bitmap.
 *
 * The walk is a cache over values the canvas holds: the operations and the pixels under them are immutable, so a walk
 * dropped between two steps is begun again from them and paints the same bytes. Its unit of rest is a band of rows.
 * Named residual. Not covered: a canvas that is painted on and never read keeps every operation since its last full
 * clear, where Chromium flushes past kMaxRecordedOpKB. An instance that shows no frames (core/rendering/rendering.h's
 * rendering_shows_frames) never flushes one by painting it, so there every canvas a script does not read back is such a
 * canvas. Next diff builds: a full-canvas opaque draw retiring the operations under it, as the full clear does, then the
 * painting members as step machines that run this walk past that size. Absence shows as: a page that draws every frame
 * without a clear growing a solving instance's heap with every frame.
 * Named residual. Not covered: one path's flattening and stroking rest nowhere. Next diff builds: a resumable
 * raster_path_flatten and raster_path_stroke. Absence shows as: a slice overrun while a path of a million segments is
 * painted. */
#ifndef ENGINE_HOST_BROWSER_CORE_CANVAS_CANVAS_FLUSH_H
#define ENGINE_HOST_BROWSER_CORE_CANVAS_CANVAS_FLUSH_H

#include <stdbool.h>
#include <stdint.h>

#include "quickjs.h"
#include "core/canvas/canvas_op.h"

/* A canvas's pixels before its operations and the newest operation: `base` is premultiplied RGBA, or NULL for a clear
   bitmap, and `opaque` a context whose alpha is false, whose clear is opaque black. */
typedef struct {
    const uint8_t *base;
    JSValueConst   ops;
    int            width, height;
    bool           opaque;
} CanvasRecording;

/* The work of painting the operation `o`, in pixels, on a bitmap of `width` by `height`. It is a function of the operation
   alone and is charged where the operation is recorded: a walk is run by whichever asker reads the bitmap first, a paint of
   the window among them, so a charge made by the walk would follow who asked. */
uint64_t canvas_flush_price(const CanvasOp *o, int width, int height);

typedef struct CanvasFlush CanvasFlush;

/* One step of painting `r` on the walk at `*cache` (NULL, or what an earlier call over the same recording left). False
   ("not yet") where it rests. True at its end, with the painted pixels at `*px` (malloc'd, the caller's) and the cache
   freed to NULL. */
bool canvas_flush_step(JSContext *ctx, const CanvasRecording *r, CanvasFlush **cache, uint8_t **px);
void canvas_flush_destroy(JSContext *ctx, void *flush);

#endif
