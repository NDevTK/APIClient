/* The decoded image of an image request. See bitmap_image.h. */
#include "core/image/bitmap_image.h"

#include <stdlib.h>

#include "check.h"
#include "core/idl_slots.h"
#include "core/layout/layout_job.h"
#include "core/svg/svg_image.h"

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

JSValue bitmap_image_new(JSContext *ctx, const uint8_t *bytes, size_t n, const ImageHeader *hdr,
                         bool cors_same_origin)
{
    JSValue img = idl_slots_new(ctx);

    DCHECK(bytes != NULL && n > 0 && hdr != NULL && hdr->width > 0 && hdr->height > 0,
           "a bitmap image was made without the bytes and size its header decoded to");
    DCHECKF(image_orientation_is_valid((int)hdr->orientation), "a bitmap image's header holds orientation %d, which "
            "the decoder answers only from EXIF's eight", (int)hdr->orientation);
    CHECK(!JS_IsException(img), "bitmap image: OOM making its record");
    CHECK(idl_slots_put(ctx, img, "bytes", JS_NewArrayBufferCopy(ctx, bytes, n)) >= 0 &&
              idl_slots_put(ctx, img, "width", JS_NewFloat64(ctx, hdr->width)) >= 0 &&
              idl_slots_put(ctx, img, "height", JS_NewFloat64(ctx, hdr->height)) >= 0 &&
              idl_slots_put(ctx, img, "orientation", JS_NewFloat64(ctx, (double)hdr->orientation)) >= 0 &&
              idl_slots_put(ctx, img, "corsSameOrigin", JS_NewBool(ctx, cors_same_origin)) >= 0 &&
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

ImageOrientation bitmap_image_orientation(JSContext *ctx, JSValueConst img)
{
    int o;

    DCHECK(JS_IsObject(img), "a bitmap image's orientation was asked of no record");
    o = (int)bi_num(ctx, img, "orientation");
    DCHECKF(image_orientation_is_valid(o), "a bitmap image record holds orientation %d; bitmap_image_new writes the "
            "header's", o);
    return (ImageOrientation)o;
}

ImageOrientation bitmap_image_drawn_orientation(JSContext *ctx, JSValueConst img, bool respect)
{
    JSValue cso = JS_GetPropertyStr(ctx, img, "corsSameOrigin");

    DCHECK(JS_IsBool(cso), "a bitmap image record holds no CORS-same-origin bit; bitmap_image_new writes it");
    if (!respect && JS_ToBool(ctx, cso)) return IMAGE_ORIENTATION_TOP_LEFT;
    return bitmap_image_orientation(ctx, img);
}

bool bitmap_image_decode_step(JSContext *ctx, JSValueConst img, ImageDecoder **cache)
{
    JSValue buf, px;
    const uint8_t *bytes;
    size_t n = 0, revealed, len = 0;
    uint32_t w, h, fw = 0, fh = 0;
    uint8_t *rgba;
    ImageDecodeStatus st;
    ImageDecoder *d;

    DCHECK(JS_IsObject(img) && cache != NULL, "an image decode was stepped with no record or no cache slot");
    px = JS_GetPropertyStr(ctx, img, "pixels");
    if (!JS_IsUndefined(px)) {
        JS_FreeValue(ctx, px);
        return true;
    }
    if (svg_image_is(ctx, img)) {
        LayoutJob *job = layout_job_take();   /* the paint reads the document's computed values */

        bitmap_image_size(ctx, img, &w, &h);
        layout_job_enter(job);
        rgba = svg_image_raster(ctx, img, w, h, (int)w, (int)h);
        layout_job_leave(job);
        layout_job_release(job);
        px = rgba != NULL ? JS_NewArrayBuffer(ctx, rgba, (size_t)w * h * 4, bi_free_pixels, NULL, false) : JS_NULL;
        CHECK(!JS_IsException(px) && JS_SetPropertyStr(ctx, img, "pixels", px) >= 0, "bitmap image: OOM holding an SVG image");
        return true;
    }
    buf = JS_GetPropertyStr(ctx, img, "bytes");
    bytes = JS_GetArrayBuffer(ctx, &n, buf);
    JS_FreeValue(ctx, buf);
    DCHECK(bytes != NULL && n > 0, "a bitmap image record holds no bytes; bitmap_image_new copies them in");
    revealed = (size_t)bi_num(ctx, img, "revealed");
    d = image_decoder_at(cache, bytes, n, IMAGE_DECODE_FIRST_FRAME, revealed);
    st = image_decoder_step(d);
    CHECK(JS_SetPropertyStr(ctx, img, "revealed", JS_NewFloat64(ctx, (double)image_decoder_revealed(d))) >= 0,
          "bitmap image: OOM writing its decode's coordinate");
    if (st == IMAGE_DECODE_MORE) return false;
    /* The decode has ended: the frame, whole or with the rows the decoder wrote and transparent black elsewhere,
       or none, which composites the same as transparent black. */
    rgba = image_decoder_take_rgba(d, &len);
    if (rgba != NULL) {
        bitmap_image_size(ctx, img, &w, &h);
        CHECK(image_decoder_size(d, &fw, &fh), "image decoder: a frame was begun with no size read");
        DCHECKF(fw == w && fh == h && len == (size_t)w * h * 4, "an image's header decoded to the encoded size "
                "%ux%u and its frame to %ux%u in %zu bytes; both are one decoder's answer over the same bytes", w, h,
                fw, fh, len);
        DCHECKF(image_decoder_orientation(d) == bitmap_image_orientation(ctx, img), "an image's header decoded to "
                "orientation %d and its frame decode to %d over the same bytes", (int)bitmap_image_orientation(ctx, img),
                (int)image_decoder_orientation(d));
        px = JS_NewArrayBuffer(ctx, rgba, len, bi_free_pixels, NULL, false);
        CHECK(!JS_IsException(px), "bitmap image: OOM holding a decoded frame");
    } else {
        px = JS_NULL;
    }
    CHECK(JS_SetPropertyStr(ctx, img, "pixels", px) >= 0, "bitmap image: OOM writing its decoded frame");
    image_decoder_free(d);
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

JSValue bitmap_image_pixels(JSContext *ctx, JSValueConst img)
{
    JSValue px = JS_GetPropertyStr(ctx, img, "pixels");

    DCHECK(!JS_IsUndefined(px), "a bitmap image's pixels were asked for before its decode ended");
    return px;
}

bool bitmap_image_is_cors_same_origin(JSContext *ctx, JSValueConst img)
{
    JSValue v = JS_GetPropertyStr(ctx, img, "corsSameOrigin");

    DCHECK(JS_IsBool(v), "a bitmap image record holds no CORS-same-origin bit; bitmap_image_new writes it");
    return JS_VALUE_GET_BOOL(v);
}
