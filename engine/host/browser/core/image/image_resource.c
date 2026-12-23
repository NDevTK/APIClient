/* See image_resource.h. */
#include "core/image/image_resource.h"

#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "core/fetch/fetch.h"
#include "core/fetch/headers.h"
#include "core/image/bitmap_image.h"
#include "core/image/image_orientation.h"
#include "core/mime/mime_type.h"
#include "core/svg/svg_document_load.h"
#include "core/svg/svg_image.h"

void image_resource_load_begin(JSContext *ctx, ImageResourceLoad *l, JSValueConst reply)
{
    HeaderList headers = { 0 };
    MimeType type;
    char *content_type, *essence;
    const unsigned char *bytes;
    size_t n = 0;

    memset(l, 0, sizeof *l);
    l->document = JS_UNDEFINED;
    l->body = fetch_reply_body(ctx, reply);
    if (JS_IsNull(reply)) return;
    fetch_reply_header_list(ctx, reply, &headers);
    content_type = header_list_get(&headers, "content-type");
    if (mime_type_extract(&type, content_type)) {
        essence = mime_type_essence(&type);
        l->svg = strcmp(essence, "image/svg+xml") == 0;
        bytes = fetch_body_bytes(ctx, l->body, &n);
        /* The document takes no address: Blink's SVGImage commits one with an empty URL. */
        if (l->svg && n > 0)
            l->load = svg_document_load_open(ctx, "about:blank", &headers, &type, essence, bytes, n, &l->document);
        free(essence);
        mime_type_free(&type);
    }
    free(content_type);
    header_list_free(&headers);
}

static ImageResourceAnswer ir_svg_step(JSContext *ctx, ImageResourceLoad *l, bool cors_same_origin, JSValue *img,
                                       ImageHeader *hdr)
{
    if (l->load == NULL) return IMAGE_RESOURCE_ERROR;
    if (!document_load_ended(l->load)) {
        document_load_step(l->load);
        return IMAGE_RESOURCE_RESTS;
    }
    svg_document_load_finish(ctx, l->load, l->document);
    l->load = NULL;
    *img = svg_image_new(ctx, l->document, cors_same_origin);
    JS_FreeValue(ctx, l->document);
    l->document = JS_UNDEFINED;
    if (JS_IsUndefined(*img)) return IMAGE_RESOURCE_ERROR;
    bitmap_image_size(ctx, *img, &hdr->width, &hdr->height);
    hdr->orientation = IMAGE_ORIENTATION_TOP_LEFT;
    return IMAGE_RESOURCE_LOADED;
}

ImageResourceAnswer image_resource_load_step(JSContext *ctx, ImageResourceLoad *l, JSValueConst reply, JSValue *img,
                                             ImageHeader *hdr)
{
    /* HTML §2.5.1's CORS-same-origin: the reply is no opaque filtered response. */
    const bool readable = JS_IsObject(reply) && fetch_reply_type(ctx, reply) != FETCH_REPLY_OPAQUE;
    const unsigned char *bytes;
    size_t n = 0;

    memset(hdr, 0, sizeof *hdr);
    *img = JS_UNDEFINED;
    if (l->svg) return ir_svg_step(ctx, l, readable, img, hdr);
    bytes = fetch_body_bytes(ctx, l->body, &n);
    switch (image_decoder_header_step(&l->decoder, bytes, n, &l->revealed, hdr)) {
    case IMAGE_HEADER_RESTS:
        return IMAGE_RESOURCE_RESTS;
    case IMAGE_HEADER_NONE:
        return IMAGE_RESOURCE_ERROR;
    case IMAGE_HEADER_SIZED:
        break;
    }
    *img = bitmap_image_new(ctx, bytes, n, hdr, readable);
    return IMAGE_RESOURCE_LOADED;
}

static void ir_decoder_destroy(JSContext *ctx, void *p)
{
    (void)ctx;
    image_decoder_free(p);
}

void image_resource_load_visit(JSContext *ctx, ImageResourceLoad *l, JSStepVisit *v)
{
    v->val(ctx, &l->body);
    v->cache(ctx, (void **)&l->decoder, ir_decoder_destroy);
    v->val(ctx, &l->document);
    if (l->load != NULL) v->tree(ctx, (void **)&l->load, NULL, 0, &document_load_step_ops);
}

ImageNaturalSize image_resource_natural_size(JSContext *ctx, JSValueConst img, bool respect)
{
    uint32_t w = 0, h = 0, dw = 0, dh = 0;

    if (svg_image_is(ctx, img)) return svg_image_natural_size(ctx, img);
    bitmap_image_size(ctx, img, &w, &h);
    image_orientation_drawn_size(bitmap_image_drawn_orientation(ctx, img, respect), w, h, &dw, &dh);
    return image_natural_size(dw, dh);
}
