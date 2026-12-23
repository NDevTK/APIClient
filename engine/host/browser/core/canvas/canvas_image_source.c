/* A CanvasImageSource's pixels — see canvas_image_source.h. */
#include <string.h>

#include <lexbor/html/html.h>

#include "check.h"
#include "quickjs-step.h"
#include "core/canvas/canvas_flush.h"
#include "core/canvas/canvas_image_source.h"
#include "core/dom/node.h"
#include "core/graphics/affine.h"
#include "core/html/html_canvas_element.h"
#include "core/html/html_image.h"
#include "core/image/bitmap_image.h"
#include <lexbor/core/base.h>

static bool cis_tag(JSValueConst v, lxb_tag_id_t tag)
{
    lxb_dom_node_t *n = node_of(v);

    return n != NULL && n->type == LXB_DOM_NODE_TYPE_ELEMENT && n->ns == LXB_NS_HTML && lxb_html_tree_node_is(n, tag);
}

bool canvas_image_source_is(JSContext *ctx, JSValueConst v)
{
    (void)ctx;
    return cis_tag(v, LXB_TAG_IMG) || cis_tag(v, LXB_TAG_CANVAS) || cis_tag(v, LXB_TAG_VIDEO);
}

static void cis_decoder_destroy(JSContext *ctx, void *p)
{
    (void)ctx;
    image_decoder_free(p);
}

void canvas_image_work_visit(JSContext *ctx, CanvasImageWork *w, JSStepVisit *v)
{
    v->cache(ctx, (void **)&w->decoder, cis_decoder_destroy);
    v->cache(ctx, (void **)&w->flush, canvas_flush_destroy);
}

/* The matrix from an encoded image's pixels to its drawn ones (core/image/image_orientation.h). */
static void cis_orient(ImageOrientation o, double w, double h, double m[6])
{
    static const int8_t LINEAR[8][4] = {
        { 1, 0, 0, 1 }, { -1, 0, 0, 1 }, { -1, 0, 0, -1 }, { 1, 0, 0, -1 },
        { 0, 1, 1, 0 }, { 0, 1, -1, 0 }, { 0, -1, -1, 0 }, { 0, -1, 1, 0 },
    };
    const int8_t *l = LINEAR[(int)o - 1];
    int i;

    for (i = 0; i < 4; i++) m[i] = l[i];
    /* The corner that lands at the origin is the one the negative axes start from. */
    m[4] = (l[0] < 0 ? w : 0) + (l[2] < 0 ? h : 0);
    m[5] = (l[1] < 0 ? w : 0) + (l[3] < 0 ? h : 0);
}

/* Named residual. Not covered: an `img` whose computed 'image-orientation' is `none`, drawn in its EXIF orientation all the
   same. Next diff builds: core/canvas/canvas_computed_style.h's read of the image's own style ahead of the drawing.
   Absence shows as: a rotated photograph under that value drawn upright by drawImage and unrotated by Chrome.
   Named residual. Not covered: an SVG image drawn at the scale of its destination; the frame at its natural size is resampled.
   Next diff builds: core/svg/svg_image.h's raster at the drawn size. Absence shows as: an icon drawn enlarged that is soft
   where Chrome's is sharp. */
static CanvasImageUsability cis_image(JSContext *ctx, JSValueConst source, CanvasImageWork *work, CanvasImage *out)
{
    lxb_dom_element_t *el = lxb_dom_interface_element(node_of(source));
    HtmlImageState state;
    ImageOrientation o;
    JSValue img;
    uint32_t w, h, dw, dh;
    double scale[6] = { 1, 0, 0, 1, 0, 0 };
    bool complete;

    state = html_image_current_request_state(ctx, el, &complete);
    if (state == HTML_IMAGE_BROKEN) return CANVAS_IMAGE_BROKEN;
    img = html_image_bitmap(ctx, el);
    if (JS_IsUndefined(img)) return CANVAS_IMAGE_BAD;
    if (!bitmap_image_decode_step(ctx, img, &work->decoder)) {
        JS_FreeValue(ctx, img);
        return CANVAS_IMAGE_NOT_YET;
    }
    bitmap_image_size(ctx, img, &w, &h);
    out->pixels = bitmap_image_pixels(ctx, img);
    out->clean = bitmap_image_is_cors_same_origin(ctx, img);
    o = bitmap_image_drawn_orientation(ctx, img, true);
    JS_FreeValue(ctx, img);
    if (JS_IsNull(out->pixels)) return CANVAS_IMAGE_BAD;
    out->width = (int)w;
    out->height = (int)h;
    out->straight = true;
    image_orientation_drawn_size(o, w, h, &dw, &dh);
    if (!html_image_drawn_dimensions(ctx, el, true, &out->drawn_w, &out->drawn_h) || out->drawn_w <= 0 || out->drawn_h <= 0) {
        out->drawn_w = dw;
        out->drawn_h = dh;
    }
    cis_orient(o, w, h, out->m);
    scale[0] = out->drawn_w / dw;
    scale[3] = out->drawn_h / dh;
    affine_multiply(out->m, scale, out->m);
    return CANVAS_IMAGE_READY;
}

static void cis_free_pixels(JSRuntime *rt, void *opaque, void *px)
{
    (void)rt; (void)opaque;
    lexbor_free(px);
}

static CanvasImageUsability cis_canvas(JSContext *ctx, JSValueConst source, CanvasImageWork *work, CanvasImage *out)
{
    CanvasBitmap b;
    uint8_t *px;
    size_t n, i;

    if (!canvas_bitmap_get(ctx, source, &b)) canvas_element_dimensions(source, &b.width, &b.height);
    if (b.width == 0 || b.height == 0) return CANVAS_IMAGE_BROKEN;
    if (!canvas_bitmap_is_backed(&b)) return CANVAS_IMAGE_BAD;
    if (!canvas_bitmap_paint_step(ctx, source, &work->flush)) return CANVAS_IMAGE_NOT_YET;
    out->width = (int)b.width;
    out->height = (int)b.height;
    out->clean = b.origin_clean;
    out->pixels = canvas_bitmap_pixels(ctx, source);
    out->inputs = canvas_bitmap_inputs(ctx, source);
    if (JS_IsNull(out->pixels)) {   /* a clear bitmap, which the drawing composites all the same */
        n = (size_t)b.width * b.height;
        px = lexbor_calloc(n, 4);
        CHECK(px != NULL, "a clear canvas's pixels could not be allocated");
        for (i = 0; b.opaque && i < n; i++) px[i * 4 + 3] = 255;
        out->pixels = JS_NewArrayBuffer(ctx, px, n * 4, cis_free_pixels, NULL, false);
        CHECK(!JS_IsException(out->pixels), "a clear canvas's pixels could not be held");
    }
    out->drawn_w = b.width;
    out->drawn_h = b.height;
    return CANVAS_IMAGE_READY;
}

CanvasImageUsability canvas_image_source_resolve(JSContext *ctx, JSValueConst source, CanvasImageWork *work,
                                                 CanvasImage *out)
{
    memset(out, 0, sizeof *out);
    out->pixels = out->inputs = JS_UNDEFINED;
    out->m[0] = out->m[3] = 1;
    if (cis_tag(source, LXB_TAG_IMG)) return cis_image(ctx, source, work, out);
    if (cis_tag(source, LXB_TAG_CANVAS)) return cis_canvas(ctx, source, work, out);
    DCHECK(cis_tag(source, LXB_TAG_VIDEO), "a CanvasImageSource is none of the interfaces canvas_image_source_is answers");
    /* "If image's readyState attribute is either HAVE_NOTHING or HAVE_METADATA, then return bad": no frame is decoded. */
    return CANVAS_IMAGE_BAD;
}
