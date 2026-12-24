/* HTML §4.12.5.1.15 "Drawing images"' CanvasImageSource: "check the usability of the image argument", and the pixels
 * drawImage and createPattern take from it.
 *
 * Named residual. Not covered: an ImageBitmap, an OffscreenCanvas and a VideoFrame, which this engine makes none of, an
 * SVG image element, and an `img` whose image is SVG or an animated image's current frame. Next diff builds: those
 * interfaces' own pixels here. Absence shows as: `ctx.drawImage(svgImg, 0, 0)` painting nothing. */
#ifndef ENGINE_HOST_BROWSER_CORE_CANVAS_CANVAS_IMAGE_SOURCE_H
#define ENGINE_HOST_BROWSER_CORE_CANVAS_CANVAS_IMAGE_SOURCE_H

#include <stdbool.h>

#include "quickjs.h"
#include "quickjs-step.h"
#include "core/image/image_decoding_store.h"

struct CanvasFlush;

/* Whether `v` is an `img`, `video` or `canvas` element. */
bool canvas_image_source_is(JSContext *ctx, JSValueConst v);

/* The walk that makes the pixels: where an image's decode is, or a canvas's painting, each a re-derivable cache. */
typedef struct {
    ImageDecodingHint  *image;
    struct CanvasFlush *flush;
} CanvasImageWork;
void canvas_image_work_visit(JSContext *ctx, CanvasImageWork *w, JSStepVisit *v);

typedef enum {
    CANVAS_IMAGE_NOT_YET,   /* the walk rests: ask again */
    CANVAS_IMAGE_BAD,       /* not usable: nothing is drawn, and createPattern answers null */
    CANVAS_IMAGE_BROKEN,    /* an InvalidStateError */
    CANVAS_IMAGE_READY
} CanvasImageUsability;

typedef struct {
    JSValue pixels;           /* `width` by `height` RGBA, of bitmap_image_pixel_bytes; owned */
    JSValue inputs;           /* a canvas's, as canvas_inputs.h's list; owned */
    int     width, height;
    bool    straight;         /* its alpha is not premultiplied */
    bool    clean;            /* a bitmap it is drawn on stays origin-clean */
    double  drawn_w, drawn_h; /* its natural size in CSS pixels, which the members' source rectangles are in */
    double  m[6];             /* the pixels' own space into that size */
} CanvasImage;

CanvasImageUsability canvas_image_source_resolve(JSContext *ctx, JSValueConst source, CanvasImageWork *work,
                                                 CanvasImage *out);

#endif
