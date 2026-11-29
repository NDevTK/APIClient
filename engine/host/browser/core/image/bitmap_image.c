/* The decoded image of an image request. See bitmap_image.h. */
#include "core/image/bitmap_image.h"

#include <stdlib.h>

#include "check.h"
#include "core/idl_slots.h"
#include "core/image/image_decoder.h"
#include "core/timing/thread_work.h"
#include "solver/metrics.h"

/* The cache: a decoder over the bytes at `bytes`, the record's ArrayBuffer storage, whose revealed count is the
   coordinate it stands at. */
struct BitmapImageDecoder {
    const uint8_t *bytes;
    size_t n;
    ImageDecoder *d;
};

static double bi_num(JSContext *ctx, JSValueConst img, const char *name)
{
    JSValue v = JS_GetPropertyStr(ctx, img, name);
    double d = 0.0;

    DCHECKF(JS_IsNumber(v), "a bitmap image record holds a non-number at `%s`, which this file writes as one", name);
    JS_ToFloat64(ctx, &d, v);
    JS_FreeValue(ctx, v);
    return d;
}

static void bi_free_pixels(JSRuntime *rt, void *opaque, void *ptr)
{
    (void)rt;
    (void)opaque;
    free(ptr);
}

JSValue bitmap_image_new(JSContext *ctx, const uint8_t *bytes, size_t n, uint32_t w, uint32_t h)
{
    JSValue img = idl_slots_new(ctx);

    DCHECK(bytes != NULL && n > 0 && w > 0 && h > 0, "a bitmap image was made without the bytes and size its header "
                                                     "decoded to");
    CHECK(!JS_IsException(img), "bitmap image: OOM making its record");
    CHECK(idl_slots_put(ctx, img, "bytes", JS_NewArrayBufferCopy(ctx, bytes, n)) >= 0 &&
              idl_slots_put(ctx, img, "width", JS_NewFloat64(ctx, w)) >= 0 &&
              idl_slots_put(ctx, img, "height", JS_NewFloat64(ctx, h)) >= 0 &&
              idl_slots_put(ctx, img, "revealed", JS_NewFloat64(ctx, 0.0)) >= 0,
          "bitmap image: OOM filling its record");
    return img;
}

void bitmap_image_size(JSContext *ctx, JSValueConst img, uint32_t *w, uint32_t *h)
{
    DCHECK(JS_IsObject(img) && w != NULL && h != NULL, "a bitmap image's size was asked of no record");
    *w = (uint32_t)bi_num(ctx, img, "width");
    *h = (uint32_t)bi_num(ctx, img, "height");
}

void bitmap_image_decoder_free(BitmapImageDecoder *c)
{
    if (c == NULL) return;
    image_decoder_free(c->d);
    free(c);
}

/* A decoder over `bytes` standing at the record's coordinate `revealed`: the bytes the record's path paid for are
   revealed again uncharged, and each of those steps answered "more" when it was paid, so the replay does too. */
static BitmapImageDecoder *bi_rebuild(const uint8_t *bytes, size_t n, size_t revealed)
{
    BitmapImageDecoder *c = malloc(sizeof *c);

    CHECK(c != NULL, "bitmap image: OOM making a decoder");
    c->bytes = bytes;
    c->n = n;
    c->d = image_decoder_new(bytes, n, IMAGE_DECODE_FIRST_FRAME);
    if (revealed == 0) return c;
    thread_work_residency_begin();
    while (image_decoder_revealed(c->d) < revealed) {
        ImageDecodeStatus st = image_decoder_step(c->d);

        DCHECKF(st == IMAGE_DECODE_MORE, "an image decode replayed to %zu of the %zu bytes its record paid for ended "
                "with %d; a decode is a function of its bytes", image_decoder_revealed(c->d), revealed, (int)st);
    }
    thread_work_residency_end();
    DCHECKF(image_decoder_revealed(c->d) == revealed, "an image decode replayed to %zu bytes, past the %zu its "
            "record paid for; a step reveals one rest unit", image_decoder_revealed(c->d), revealed);
    METRIC_ADD(image_decodes_rederived, 1);
    return c;
}

bool bitmap_image_decode_step(JSContext *ctx, JSValueConst img, BitmapImageDecoder **cache)
{
    JSValue buf, px;
    const uint8_t *bytes;
    size_t n = 0, revealed, len = 0;
    uint32_t w, h, fw = 0, fh = 0;
    uint8_t *rgba;
    ImageDecodeStatus st;
    BitmapImageDecoder *c;

    DCHECK(JS_IsObject(img) && cache != NULL, "an image decode was stepped with no record or no cache slot");
    px = JS_GetPropertyStr(ctx, img, "pixels");
    if (!JS_IsUndefined(px)) {
        JS_FreeValue(ctx, px);
        return true;
    }
    buf = JS_GetPropertyStr(ctx, img, "bytes");
    bytes = JS_GetArrayBuffer(ctx, &n, buf);
    JS_FreeValue(ctx, buf);
    DCHECK(bytes != NULL && n > 0, "a bitmap image record holds no bytes; bitmap_image_new copies them in");
    revealed = (size_t)bi_num(ctx, img, "revealed");
    c = *cache;
    if (c == NULL || c->bytes != bytes || c->n != n || image_decoder_revealed(c->d) != revealed) {
        bitmap_image_decoder_free(c);
        c = *cache = bi_rebuild(bytes, n, revealed);
    }
    st = image_decoder_step(c->d);
    CHECK(JS_SetPropertyStr(ctx, img, "revealed", JS_NewFloat64(ctx, (double)image_decoder_revealed(c->d))) >= 0,
          "bitmap image: OOM writing its decode's coordinate");
    if (st == IMAGE_DECODE_MORE) return false;
    /* The decode has ended: the frame, whole or with the rows the decoder wrote and transparent black elsewhere,
       or none, which composites the same as transparent black. */
    rgba = image_decoder_take_rgba(c->d, &len);
    if (rgba != NULL) {
        bitmap_image_size(ctx, img, &w, &h);
        CHECK(image_decoder_size(c->d, &fw, &fh), "image decoder: a frame was begun with no size read");
        DCHECKF(fw == w && fh == h && len == (size_t)w * h * 4, "an image's header decoded to %ux%u and its frame "
                "to %ux%u in %zu bytes; both are one decoder's answer over the same bytes", w, h, fw, fh, len);
        px = JS_NewArrayBuffer(ctx, rgba, len, bi_free_pixels, NULL, false);
        CHECK(!JS_IsException(px), "bitmap image: OOM holding a decoded frame");
    } else {
        px = JS_NULL;
    }
    CHECK(JS_SetPropertyStr(ctx, img, "pixels", px) >= 0, "bitmap image: OOM writing its decoded frame");
    bitmap_image_decoder_free(c);
    *cache = NULL;
    return true;
}

bool bitmap_image_frame(JSContext *ctx, JSValueConst img, const uint8_t **rgba, uint32_t *w, uint32_t *h)
{
    JSValue px;
    size_t len = 0;

    DCHECK(JS_IsObject(img) && rgba != NULL, "a bitmap image's frame was asked of no record");
    px = JS_GetPropertyStr(ctx, img, "pixels");
    if (JS_IsUndefined(px)) return false;
    bitmap_image_size(ctx, img, w, h);
    *rgba = JS_IsNull(px) ? NULL : JS_GetArrayBuffer(ctx, &len, px);
    DCHECKF(JS_IsNull(px) || (*rgba != NULL && len == (size_t)*w * *h * 4),
            "a bitmap image's frame holds %zu bytes for its %ux%u size; this file writes the decoder's whole frame",
            len, *w, *h);
    /* The record holds the buffer, so the borrowed pointer outlives this reference. */
    JS_FreeValue(ctx, px);
    return true;
}
