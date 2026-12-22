/* HTML §4.12.5 "The canvas element" — `getContext`, the element's BITMAP, and the canvas context mode.
 *
 * WHAT IS HERE IS THE ELEMENT'S HALF AND NOT THE CONTEXT'S. §4.12.5 gives the canvas element three things of
 * its own: a bitmap, a canvas context mode, and the `getContext` table that moves between modes. The rendering
 * context is a different interface in a different section (§4.12.5.1 "The 2D rendering context") and lives in
 * core/canvas/canvas_rendering_context_2d.h; the two meet at the 2D context creation algorithm, which this
 * file CALLS and that one OWNS. Splitting them the other way — a context that reached into the element's
 * storage — would put §4.12.5's bitmap behind whichever context landed first, which is the mistake
 * core/canvas/canvas_path.h already names for the `CanvasPath` mixin.
 *
 * The bitmap is a recording: the pixels last painted, and the operations recorded on them since
 * (core/canvas/canvas_op.h). Both are JS values the element's record holds and nothing writes once it does, so a flow's
 * painting is a captured write of one slot, a fork shares its parent's bitmap, and a parked flow takes it along. The
 * pixels are painted where something reads them (canvas_bitmap_paint_step), premultiplied, as Chromium stores them: HTML
 * §4.12.5.7 "Premultiplied alpha and the 2D rendering context" allows the loss a round trip through getImageData shows.
 *
 * A canvas in context mode none has no bitmap here: its only observable is its dimensions, which
 * core/layout/replaced_element.c derives from the content attributes. */
#ifndef ENGINE_HOST_BROWSER_CORE_HTML_HTML_CANVAS_ELEMENT_H
#define ENGINE_HOST_BROWSER_CORE_HTML_HTML_CANVAS_ELEMENT_H

#include <stdbool.h>
#include <stdint.h>

#include <lexbor/dom/dom.h>

#include "quickjs.h"

/* §4.12.5's canvas context mode, in the column order of `getContext`'s own table. `none` is 0 because it is
   the mode a canvas is in "when its canvas context mode is none", which is every canvas until getContext. */
typedef enum {
    CANVAS_MODE_NONE = 0,
    CANVAS_MODE_2D,
    CANVAS_MODE_BITMAPRENDERER,
    CANVAS_MODE_WEBGL,
    CANVAS_MODE_WEBGL2,
    CANVAS_MODE_WEBGPU,
    CANVAS_MODE_PLACEHOLDER
} CanvasContextMode;

/* Declared once per AGENT: the `getContext` declaration and the element state slot key. */
void html_canvas_element_declare(JSContext *ctx);

/* §4.12.5's members on HTMLCanvasElement.prototype, handed the prototype by core/html/html_element.c, which
   owns the element-interface table — see html_dialog.h for why the prototype is passed rather than reached
   for. */
void html_canvas_install(JSContext *ctx, JSValueConst canvas_proto);

void html_canvas_element_free(JSRuntime *rt);

/* DOM §4.9's attribute change steps for a canvas's `width` and `height`: a canvas in context mode 2d sets its bitmap's
   dimensions to them, "even if" the value "is the same", which clears the bitmap and resets the context. */
void html_canvas_attr_changed(JSContext *ctx, lxb_dom_element_t *el, const char *ns, const char *local);

/* ---- the bitmap, for the rendering context that shares it ------------------------------------------------- */

/* THE ELEMENT'S BITMAP, RESOLVED THROUGH THE ELEMENT AND NEVER CACHED BY A CONTEXT. The 2D context creation
   algorithm's step 4 is "Set context's output bitmap to the same bitmap as target's bitmap (so that they are
   shared)", and a context that copied a pointer would hold a SECOND name for one thing, free to go stale the
   moment `set bitmap dimensions` resizes it. The context holds its `canvas` back-reference — which step 3
   initializes and which the IDL exposes anyway — and asks through it, so there is one name for the bitmap and
   sharing is a property of the lookup rather than of anybody's bookkeeping. */
typedef struct {
    uint32_t width;
    uint32_t height;
    bool     origin_clean;
    bool     opaque;                /* a context whose alpha is false: a clear bitmap is opaque black */
    bool     painted;               /* no recorded operation is left to paint */
    const uint8_t *premultiplied;   /* 4 * width * height bytes, row-major, borrowed from the canvas until its next
                                       write; NULL for a clear bitmap, and where it is not `painted` */
} CanvasBitmap;

/* Whether the bitmap has pixels to paint on: a nonzero area, and Chromium's limits (HTMLCanvasElement's kMaxSkiaDim and
   CanvasResourceProvider's kMaxCanvasArea) on a side and on the area, past which its canvas draws nothing and reads
   transparent black. */
static inline bool canvas_bitmap_is_backed(const CanvasBitmap *b)
{
    return b->width != 0 && b->height != 0 && b->width <= 65535 && b->height <= 65535 &&
           (uint64_t)b->width * b->height <= 268435456u;
}

/* Resolve `canvas`'s bitmap. False when the element has none, which is every canvas in context mode none and every canvas
   no flow has reached. Never throws, and never mints the element's record. */
bool canvas_bitmap_get(JSContext *ctx, JSValueConst canvas, CanvasBitmap *out);

/* One step of painting the canvas's recorded operations on the caller's walk `*cache` (NULL, or what an earlier call left;
   core/canvas/canvas_flush.h's canvas_flush_destroy frees it). True once the bitmap is painted, or has no pixels. */
struct CanvasFlush;
bool canvas_bitmap_paint_step(JSContext *ctx, JSValueConst canvas, struct CanvasFlush **cache);

/* The newest operation recorded on the bitmap, or null: what the next one is made after. Owned. */
JSValue canvas_bitmap_operations(JSContext *ctx, JSValueConst canvas);
/* `op`, made after canvas_bitmap_operations' answer, is the newest from here on. Taken. */
void canvas_bitmap_record(JSContext *ctx, JSValueConst canvas, JSValue op);
/* A painted bitmap's premultiplied pixels as the ArrayBuffer the canvas holds, or null for a clear one. Owned. */
JSValue canvas_bitmap_pixels(JSContext *ctx, JSValueConst canvas);
/* The numeric values of the canvas's width and height content attributes, which its bitmap has with no context. */
void canvas_element_dimensions(JSValueConst canvas, uint32_t *width, uint32_t *height);
/* §4.12.5.1.2: the bitmap's origin-clean flag to false. */
void canvas_bitmap_taint(JSContext *ctx, JSValueConst canvas);

/* The unknowns painted on the bitmap since it was last clear, as core/canvas/canvas_inputs.h's list, owned; and a list
   (taken) joined to it. */
JSValue canvas_bitmap_inputs(JSContext *ctx, JSValueConst canvas);
void canvas_bitmap_note_inputs(JSContext *ctx, JSValueConst canvas, JSValue list);

/* §4.12.5.1's "set bitmap dimensions to width and height", steps 2 to 5 — step 1 is *reset the rendering context
   to its default state*, which the CONTEXT owns and calls this from, so that the one algorithm is not split
   across two files in an order neither of them states. The new bitmap is clear and holds no pixels, and the two
   content attributes are written back to match. Returns -1 with an exception pending. */
int canvas_bitmap_set_dimensions(JSContext *ctx, JSValueConst canvas, uint32_t width, uint32_t height);

/* Clear the bitmap to transparent black, dropping what was recorded on it, or — when `opaque` — to opaque black, which is
   §4.12.5.1.2's "the bitmap of such a context starts off as opaque black instead of transparent black" for a
   context whose `alpha` is false. */
void canvas_bitmap_clear(JSContext *ctx, JSValueConst canvas, bool opaque);

/* The same, with the creation algorithm's step 5 argument — "the numeric values of target's width and height
   content attributes" — read here because §4.12.5's 300/150 defaults are this component's. */
int canvas_bitmap_set_dimensions_from_attributes(JSContext *ctx, JSValueConst canvas);

/* The canvas's context mode, and the context object it is in that mode with (JS_NULL in mode none). The second
   is what `getContext`'s "Return the same object as was returned the last time the method was invoked with
   this same first argument" cell answers with; the caller owns the returned value. */
CanvasContextMode canvas_context_mode(JSContext *ctx, JSValueConst canvas);

/* Whether `v` is a `canvas` element — asked of the NODE, which is what §4.12.5 says a canvas element is. */
bool canvas_element_is(JSValueConst v);

#endif /* ENGINE_HOST_BROWSER_CORE_HTML_HTML_CANVAS_ELEMENT_H */
