/* An image request's image data and its decoded first frame, Blink's BitmapImage over core/image/image_decoder.h.
 * The record is a JS object the request's own record holds, so its bytes, its decode's progress and its frame fork
 * and park with the flow, and a frame is decoded once per flow and read by every later paint. Its members:
 * `bytes` (the encoded ArrayBuffer), `width` and `height` (the encoded size its header gave, which the frame has),
 * `orientation` (the EXIF orientation the frame is drawn with, core/image/image_orientation.h), `corsSameOrigin`
 * (HTML §2.5.1's CORS-same-origin: the reply was not an opaque filtered response), `revealed` (the
 * bytes the decode has revealed, the decode's path coordinate) and, once the decode has ended, `pixels` (the
 * frame as non-premultiplied RGBA8 in its encoded orientation, top row first, or null when the decoder produced
 * none).
 * An SVG image's record (core/svg/svg_image.h) holds `document` for `bytes`, and its frame is the document painted at its size.
 * Named residual. Not covered: one step paints that whole document. Next diff builds: a paint walk that rests at the work
 * quantum. Absence shows as: drawImage() of a large SVG image holding the thread for longer than a quantum.
 * The decoder is a re-derivable cache over `bytes` and `revealed` (image_decoder_at), held by whoever steps it
 * and never copied: one whose coordinate is not the record's (after a fork, a park or a shed) is rebuilt by
 * revealing the paid bytes again in a residency span, so the decode charges each byte once on the flow's path. */
#ifndef ENGINE_HOST_BROWSER_CORE_IMAGE_BITMAP_IMAGE_H
#define ENGINE_HOST_BROWSER_CORE_IMAGE_BITMAP_IMAGE_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include "core/image/image_decoder.h"
#include "quickjs.h"

/* A new record over a copy of `bytes[0 .. n)`, whose header decoded to `hdr` (a nonzero size, asserted), from a
   reply that was or was not CORS-same-origin, with nothing revealed. Owned. */
JSValue bitmap_image_new(JSContext *ctx, const uint8_t *bytes, size_t n, const ImageHeader *hdr,
                         bool cors_same_origin);

/* The encoded size the record was made with, which its frame has. */
void bitmap_image_size(JSContext *ctx, JSValueConst img, uint32_t *w, uint32_t *h);

/* The EXIF orientation the record's frame carries. */
ImageOrientation bitmap_image_orientation(JSContext *ctx, JSValueConst img);

/* The orientation the frame is drawn with where `respect` says whether the element's `image-orientation` is
   `from-image`: Blink's ImageResourceContent::ForceOrientationIfNecessary respects the EXIF orientation of an
   image that is not CORS-same-origin whatever the property says (measured in Chrome 155: a cross-origin
   oriented JPEG under `image-orientation: none` lays out rotated). */
ImageOrientation bitmap_image_drawn_orientation(JSContext *ctx, JSValueConst img, bool respect);

/* One rest unit of `img`'s decode on the caller's cache `*cache` (NULL, or one an earlier call left), which this
   makes or rebuilds when it is not at the record's coordinate. Writes the new coordinate, and at the decode's
   end the frame, to the record, and frees the cache to NULL. True once the decode has ended (at this call or
   before, when no unit is spent), false when it rests. The cache is the caller's to free (image_decoder_free);
   it borrows the record's bytes, so it is used only while the record is unchanged. */
bool bitmap_image_decode_step(JSContext *ctx, JSValueConst img, ImageDecoder **cache);

/* The decoded frame: false while the decode has not ended; true once it has, with `*rgba` borrowed from the
   record (valid while the caller holds `img`), or NULL when the decoder produced no frame, and the size. */
bool bitmap_image_frame(JSContext *ctx, JSValueConst img, const uint8_t **rgba, uint32_t *w, uint32_t *h);

/* The frame bitmap_image_frame answers as the ArrayBuffer the record holds, which nothing writes, or null for none. Owned;
   asked once the decode has ended. */
JSValue bitmap_image_pixels(JSContext *ctx, JSValueConst img);
/* Whether the reply was CORS-same-origin, so a page may read the image's pixels. */
bool bitmap_image_is_cors_same_origin(JSContext *ctx, JSValueConst img);

#endif
