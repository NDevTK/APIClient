/* See svg_image.h. */
#include "core/svg/svg_image.h"

#include <math.h>
#include <stdlib.h>
#include <string.h>

#include <lexbor/dom/dom.h>

#include "check.h"
#include "core/dom/node.h"
#include "core/dom/node_interface.h"
#include "core/graphics/raster_surface.h"
#include "core/idl_slots.h"
#include "core/layout/layout_job.h"
#include "core/image/image_orientation.h"
#include "core/paint/display_list.h"
#include "core/paint/display_list_raster.h"
#include "core/paint/svg_paint.h"
#include "core/svg/svg_geometry.h"
#include "core/svg/svg_length.h"

/* css-images-3 §4.3.1's default object size for an image that states none, an `img` element's 300 by 150. */
static const double SI_DEFAULT[2] = { 300.0, 150.0 };

static lxb_dom_element_t *si_document_root(JSValueConst document)
{
    lxb_dom_element_t *root = lxb_dom_document_element(lxb_dom_interface_document(node_of(document)));

    if (root == NULL || lxb_dom_interface_node(root)->ns != LXB_NS_SVG || !svg_geometry_name_is(root, "svg")) return NULL;
    return root;
}

/* The root's `name` attribute as a natural dimension; false where it states none. */
static bool si_dimension(lxb_dom_element_t *root, const char *name, SvgAxis axis, double *out)
{
    char *v = svg_attr(root, name);
    bool has = v != NULL && strchr(v, '%') == NULL && svg_length(root, v, axis, 0.0, 0.0, out);

    free(v);
    if (has) *out = fmax(0.0, *out);
    return has;
}

static bool si_stretches(lxb_dom_element_t *root)
{
    char *v = svg_attr(root, "preserveAspectRatio");
    const char *p = v;
    bool none;

    while (p != NULL && svg_wsp(*p)) p++;
    none = p != NULL && strncmp(p, "none", 4) == 0;
    free(v);
    return none;
}

static ImageNaturalSize si_natural(lxb_dom_element_t *root)
{
    ImageNaturalSize n = { false, false, false, 0.0, 0.0, 0.0 };
    double vb[4];

    n.has_width = si_dimension(root, "width", SVG_AXIS_X, &n.width);
    n.has_height = si_dimension(root, "height", SVG_AXIS_Y, &n.height);
    if (n.has_width && n.has_height) return image_natural_size(n.width, n.height);
    if (si_stretches(root)) return (ImageNaturalSize){ false, false, false, 0.0, 0.0, 0.0 };
    if (svg_geometry_viewbox(root, vb) && vb[2] > 0.0 && vb[3] > 0.0) {
        n.has_ratio = true;
        n.ratio = vb[2] / vb[3];
    }
    return n;
}

/* A natural dimension of the record, null where the image has none. */
static bool si_put_dimension(JSContext *ctx, JSValueConst img, const char *name, bool has, double v)
{
    return idl_slots_put(ctx, img, name, has ? JS_NewFloat64(ctx, v) : JS_NULL) >= 0;
}

static bool si_dimension_of(JSContext *ctx, JSValueConst img, const char *name, double *out)
{
    JSValue v = JS_GetPropertyStr(ctx, img, name);
    bool has = JS_IsNumber(v);

    DCHECKF(has || JS_IsNull(v), "an SVG image's record states no `%s`; svg_image_new writes a number or null", name);
    *out = 0.0;
    if (has) JS_ToFloat64(ctx, out, v);
    JS_FreeValue(ctx, v);
    return has;
}

JSValue svg_image_new(JSContext *ctx, JSValueConst document, bool cors_same_origin)
{
    lxb_dom_element_t *root = si_document_root(document);
    LayoutJob *job;
    const bool none[2] = { false, false };
    ImageNaturalSize n;
    double size[2];
    JSValue img;

    if (root == NULL) return JS_UNDEFINED;
    /* A length in `em` reads the root's font size. */
    job = layout_job_take();
    layout_job_enter(job);
    n = si_natural(root);
    layout_job_leave(job);
    layout_job_release(job);
    image_concrete_size(&n, none, SI_DEFAULT, SI_DEFAULT, size);
    img = idl_slots_new(ctx);
    CHECK(!JS_IsException(img), "svg image: OOM making its record");
    CHECK(idl_slots_put(ctx, img, "document", JS_DupValue(ctx, document)) >= 0 &&
              idl_slots_put(ctx, img, "width", JS_NewFloat64(ctx, round(size[0]))) >= 0 &&
              idl_slots_put(ctx, img, "height", JS_NewFloat64(ctx, round(size[1]))) >= 0 &&
              idl_slots_put(ctx, img, "orientation", JS_NewFloat64(ctx, IMAGE_ORIENTATION_TOP_LEFT)) >= 0 &&
              idl_slots_put(ctx, img, "corsSameOrigin", JS_NewBool(ctx, cors_same_origin)) >= 0 &&
              si_put_dimension(ctx, img, "naturalWidth", n.has_width, n.width) &&
              si_put_dimension(ctx, img, "naturalHeight", n.has_height, n.height) &&
              si_put_dimension(ctx, img, "naturalRatio", n.has_ratio, n.ratio),
          "svg image: OOM filling its record");
    return img;
}

bool svg_image_is(JSContext *ctx, JSValueConst img)
{
    JSValue doc = JS_GetPropertyStr(ctx, img, "document");
    bool is = JS_IsObject(doc);

    JS_FreeValue(ctx, doc);
    return is;
}

lxb_dom_element_t *svg_image_root(JSContext *ctx, JSValueConst img)
{
    JSValue doc = JS_GetPropertyStr(ctx, img, "document");
    lxb_dom_element_t *root;

    DCHECK(JS_IsObject(doc), "an image record that holds no document was read as an SVG image");
    root = si_document_root(doc);
    DCHECK(root != NULL, "an SVG image's document lost its svg root; svg_image_new admits no other and no script reaches it");
    JS_FreeValue(ctx, doc);
    return root;
}

ImageNaturalSize svg_image_natural_size(JSContext *ctx, JSValueConst img)
{
    ImageNaturalSize n;

    n.has_width = si_dimension_of(ctx, img, "naturalWidth", &n.width);
    n.has_height = si_dimension_of(ctx, img, "naturalHeight", &n.height);
    n.has_ratio = si_dimension_of(ctx, img, "naturalRatio", &n.ratio);
    return n;
}

uint8_t *svg_image_raster(JSContext *ctx, JSValueConst img, double w, double h, int pw, int ph)
{
    ImageNaturalSize n = svg_image_natural_size(ctx, img);
    const CssPx box[4] = { css_px(0), css_px(0), css_px(w), css_px(h) };
    DisplayListRasterCount count;
    RasterSurface s;
    DisplayList dl;

    if (pw <= 0 || ph <= 0 || !(w > 0.0) || !(h > 0.0)) return NULL;
    display_list_init(&dl);
    svg_paint_image(svg_image_root(ctx, img), &n, 1.0, box, &dl);
    raster_surface_init(&s, pw, ph);
    display_list_raster(&dl, pw / w, &s, &count);
    display_list_free(&dl);
    return s.px;
}
