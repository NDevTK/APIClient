/* An image request's image data and its decoded first frame, Blink's BitmapImage over core/image/image_decoder.h.
 * The record is a JS object the request's own record holds, so its bytes, its decode's progress and its frame fork
 * and park with the flow, and a frame is decoded once per flow and read by every later paint. Its members:
 * `bytes` (the encoded ArrayBuffer), `width` and `height` (the natural size its header gave), `revealed` (the
 * bytes the decode has revealed, the decode's path coordinate) and, once the decode has ended, `pixels` (the
 * frame as non-premultiplied RGBA8, top row first, or null when the decoder produced none).
 * The decoder is a re-derivable cache over `bytes` and `revealed` (BitmapImageDecoder), held by whoever steps it
 * and never copied: one whose coordinate is not the record's (after a fork, a park or a shed) is rebuilt by
 * revealing the paid bytes again in a residency span, so the decode charges each byte once on the flow's path. */
#ifndef ENGINE_HOST_BROWSER_CORE_IMAGE_BITMAP_IMAGE_H
#define ENGINE_HOST_BROWSER_CORE_IMAGE_BITMAP_IMAGE_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include "quickjs.h"

/* A new record over a copy of `bytes[0 .. n)`, whose header decoded to `w` by `h` (both nonzero, asserted), with
   nothing revealed. Owned. */
JSValue bitmap_image_new(JSContext *ctx, const uint8_t *bytes, size_t n, uint32_t w, uint32_t h);

/* The natural size the record was made with. */
void bitmap_image_size(JSContext *ctx, JSValueConst img, uint32_t *w, uint32_t *h);

typedef struct BitmapImageDecoder BitmapImageDecoder;

/* One rest unit of `img`'s decode on the caller's cache `*cache` (NULL, or one an earlier call left), which this
   makes or rebuilds when it is not at the record's coordinate. Writes the new coordinate, and at the decode's
   end the frame, to the record. True once the decode has ended (at this call or before, when no unit is spent),
   false when it rests. The cache is the caller's to free; it borrows the record's bytes, so it is used only while
   the record is unchanged. */
bool bitmap_image_decode_step(JSContext *ctx, JSValueConst img, BitmapImageDecoder **cache);
void bitmap_image_decoder_free(BitmapImageDecoder *cache);

/* The decoded frame: false while the decode has not ended; true once it has, with `*rgba` borrowed from the
   record (valid while the caller holds `img`), or NULL when the decoder produced no frame, and the size. */
bool bitmap_image_frame(JSContext *ctx, JSValueConst img, const uint8_t **rgba, uint32_t *w, uint32_t *h);

#endif
