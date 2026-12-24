/* An image request's image data, Blink's BitmapImage over core/image/image_decoding_store.h.
 * The record is a JS object the request's own record holds, so its bytes and what the path has paid of its decode fork
 * and park with the flow, and its frame is the process's. Its members:
 * `bytes` (the encoded ArrayBuffer), `width` and `height` (the encoded size its header gave, which the frame has),
 * `orientation` (the EXIF orientation the frame is drawn with, core/image/image_orientation.h), `corsSameOrigin`
 * (HTML §2.5.1's CORS-same-origin: the reply was not an opaque filtered response), `steps` (how many of the frame's
 * decode the path has paid for) and `decoded` (whether that is all of them).
 * An SVG image's record (core/svg/svg_image.h) holds `document` for `bytes`. Its frame is the document painted at its size, which
 * is the world's, so once painted it is the record's `pixels`, an ArrayBuffer.
 * Named residual. Not covered: one step paints that whole document. Next diff builds: a paint walk that rests at the work
 * quantum. Absence shows as: drawImage() of a large SVG image holding the thread for longer than a quantum. */
#ifndef ENGINE_HOST_BROWSER_CORE_IMAGE_BITMAP_IMAGE_H
#define ENGINE_HOST_BROWSER_CORE_IMAGE_BITMAP_IMAGE_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include "core/image/image_decoding_store.h"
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

/* One rest unit of `img`'s decode, charged and written to the record. True once the path has paid for all of it (at this call or
   before, when no unit is spent), false when it rests. `*hint` is image_decoding_step's, and NULL
   once this is true. */
bool bitmap_image_decode_step(JSContext *ctx, JSValueConst img, ImageDecodingHint **hint);

/* The decoded frame, non-premultiplied RGBA8 in its encoded orientation, top row first: false while the decode has not ended;
   true once it has, with `*rgba` valid until the running step rests, or NULL when the decoder produced no frame, and the size. */
bool bitmap_image_frame(JSContext *ctx, JSValueConst img, const uint8_t **rgba, uint32_t *w, uint32_t *h);

/* The frame bitmap_image_frame answers as a value to hold, which nothing writes, or null for none. Owned; asked once the decode has
   ended. Its bytes are bitmap_image_pixel_bytes'. */
JSValue bitmap_image_pixels(JSContext *ctx, JSValueConst img);
/* The `*n` bytes of a value bitmap_image_pixels answered or of an ArrayBuffer, valid until the running step rests. */
const uint8_t *bitmap_image_pixel_bytes(JSContext *ctx, JSValueConst pixels, size_t *n);
/* Whether the reply was CORS-same-origin, so a page may read the image's pixels. */
bool bitmap_image_is_cors_same_origin(JSContext *ctx, JSValueConst img);

#endif
