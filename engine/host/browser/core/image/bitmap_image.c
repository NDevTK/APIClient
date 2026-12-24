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
              idl_slots_put(ctx, img, "steps", JS_NewFloat64(ctx, 0.0)) >= 0 &&
              idl_slots_put(ctx, img, "decoded", JS_FALSE) >= 0,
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

/* The frame of an SVG image, painted once: undefined before. */
static JSValue bi_svg_pixels(JSContext *ctx, JSValueConst img, bool paint)
{
    JSValue px = JS_GetPropertyStr(ctx, img, "pixels");
    LayoutJob *job;
    uint8_t *rgba;
    uint32_t w, h;

    if (!paint || !JS_IsUndefined(px)) return px;
    job = layout_job_take();   /* the paint reads the document's computed values */
    bitmap_image_size(ctx, img, &w, &h);
    layout_job_enter(job);
    rgba = svg_image_raster(ctx, img, w, h, (int)w, (int)h);
    layout_job_leave(job);
    layout_job_release(job);
    px = rgba != NULL ? JS_NewArrayBuffer(ctx, rgba, (size_t)w * h * 4, bi_free_pixels, NULL, false) : JS_NULL;
    CHECK(!JS_IsException(px) && JS_SetPropertyStr(ctx, img, "pixels", JS_DupValue(ctx, px)) >= 0,
          "bitmap image: OOM holding an SVG image");
    return px;
}

static bool bi_decoded(JSContext *ctx, JSValueConst img)
{
    JSValue v = JS_GetPropertyStr(ctx, img, "decoded");

    DCHECK(JS_IsBool(v), "a bitmap image record does not say whether its decode has ended; bitmap_image_new writes it");
    return JS_VALUE_GET_BOOL(v);
}

/* The record's encoded bytes, which it holds. */
static const uint8_t *bi_bytes(JSContext *ctx, JSValueConst img, size_t *n)
{
    JSValue buf = JS_GetPropertyStr(ctx, img, "bytes");
    const uint8_t *bytes = JS_GetArrayBuffer(ctx, n, buf);

    JS_FreeValue(ctx, buf);
    DCHECK(bytes != NULL && *n > 0, "a bitmap image record holds no bytes; bitmap_image_new copies them in");
    return bytes;
}

static void bi_check_header(JSContext *ctx, JSValueConst img, const ImageDecoding *d)
{
    uint32_t w, h;

    bitmap_image_size(ctx, img, &w, &h);
    CHECKF(d->rgba == NULL || (d->header.width == w && d->header.height == h), "an image's header decoded to %ux%u and its "
           "frame to %ux%u; both are one decoder's answer over the same bytes", w, h, d->header.width, d->header.height);
    DCHECK(d->rgba == NULL || d->header.orientation == bitmap_image_orientation(ctx, img),
           "an image's header and its frame decoded to two orientations over the same bytes");
}

static bool bi_decode_step(JSContext *ctx, JSValueConst img, ImageDecodingHint **hint)
{
    const ImageDecoding *d;
    const uint8_t *bytes;
    uint32_t steps;
    size_t n = 0;

    DCHECK(JS_IsObject(img) && hint != NULL, "an image decode was stepped with no record or nowhere for its hint");
    if (svg_image_is(ctx, img)) {
        JS_FreeValue(ctx, bi_svg_pixels(ctx, img, true));
        return true;
    }
    if (bi_decoded(ctx, img)) return true;
    bytes = bi_bytes(ctx, img, &n);
    steps = (uint32_t)bi_num(ctx, img, "steps");
    d = image_decoding_step(bytes, n, &steps, hint);
    CHECK(JS_SetPropertyStr(ctx, img, "steps", JS_NewFloat64(ctx, steps)) >= 0, "bitmap image: OOM writing its decode's steps");
    if (d == NULL) return false;
    bi_check_header(ctx, img, d);
    CHECK(JS_SetPropertyStr(ctx, img, "decoded", JS_TRUE) >= 0, "bitmap image: OOM writing its decode's end");
    return true;
}

bool bitmap_image_decode_step(JSContext *ctx, JSValueConst img, ImageDecodingHint **hint)
{
    if (!bi_decode_step(ctx, img, hint)) return false;
    free(*hint);
    *hint = NULL;
    return true;
}

bool bitmap_image_frame(JSContext *ctx, JSValueConst img, const uint8_t **rgba, uint32_t *w, uint32_t *h)
{
    const ImageDecoding *d;
    const uint8_t *bytes;
    size_t n = 0;

    DCHECK(JS_IsObject(img) && rgba != NULL, "a bitmap image's frame was asked of no record");
    bitmap_image_size(ctx, img, w, h);
    if (svg_image_is(ctx, img)) {
        JSValue px = bi_svg_pixels(ctx, img, false);
        const bool painted = !JS_IsUndefined(px);

        *rgba = !painted || JS_IsNull(px) ? NULL : JS_GetArrayBuffer(ctx, &n, px);
        /* The record holds the buffer, so the borrowed pointer outlives this reference. */
        JS_FreeValue(ctx, px);
        return painted;
    }
    if (!bi_decoded(ctx, img)) return false;
    bytes = bi_bytes(ctx, img, &n);
    d = image_decoding_of(bytes, n);
    bi_check_header(ctx, img, d);
    *rgba = d->rgba;
    return true;
}

JSValue bitmap_image_pixels(JSContext *ctx, JSValueConst img)
{
    const uint8_t *rgba;
    uint32_t w, h;

    CHECK(bitmap_image_frame(ctx, img, &rgba, &w, &h), "a bitmap image's pixels were asked for before its decode ended");
    return rgba == NULL ? JS_NULL : JS_DupValue(ctx, img);
}

const uint8_t *bitmap_image_pixel_bytes(JSContext *ctx, JSValueConst pixels, size_t *n)
{
    const uint8_t *rgba;
    uint32_t w, h;

    if (JS_IsArrayBuffer(pixels)) return JS_GetArrayBuffer(ctx, n, pixels);
    if (!bitmap_image_frame(ctx, pixels, &rgba, &w, &h)) return NULL;
    *n = (size_t)w * h * 4;
    return rgba;
}

bool bitmap_image_is_cors_same_origin(JSContext *ctx, JSValueConst img)
{
    JSValue v = JS_GetPropertyStr(ctx, img, "corsSameOrigin");

    DCHECK(JS_IsBool(v), "a bitmap image record holds no CORS-same-origin bit; bitmap_image_new writes it");
    return JS_VALUE_GET_BOOL(v);
}
