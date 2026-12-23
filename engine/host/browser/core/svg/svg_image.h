/* An SVG document as an image's data: Blink's SVGImage. The record is a core/image/bitmap_image.h record whose frame is painted
 * from its `document` rather than decoded from bytes, and which states its natural dimensions (`naturalWidth`,
 * `naturalHeight` and `naturalRatio`, null for none), so a reader of pixels takes it as any other image, and a painter draws its
 * vector content at the size it is drawn (core/paint/svg_paint.h's svg_paint_image).
 *
 * Named residual. Not covered: the image document's own viewport, that of the size it is drawn at, for its media queries and
 * viewport units, and a nested document's fetches of `data:` resources. Next diff builds: a viewport the document states in place
 * of its realm's. Absence shows as: an SVG image with a `max-width` media query styled by the window's width. */
#ifndef ENGINE_HOST_BROWSER_CORE_SVG_SVG_IMAGE_H
#define ENGINE_HOST_BROWSER_CORE_SVG_SVG_IMAGE_H

#include <stdbool.h>

#include <lexbor/dom/interfaces/element.h>

#include "quickjs.h"

#include "core/image/image_size.h"

/* The record of the parsed `document`, from a reply that was or was not CORS-same-origin. Owned; JS_UNDEFINED where the document
   element is no `svg` element in the SVG namespace, which an ill-formed file's is not: such a file is no image in Chrome
   159.0.8154.112. */
JSValue svg_image_new(JSContext *ctx, JSValueConst document, bool cors_same_origin);

/* Whether image record `img` holds a document. */
bool svg_image_is(JSContext *ctx, JSValueConst img);

/* The document element of `img`, whose record owns it. */
lxb_dom_element_t *svg_image_root(JSContext *ctx, JSValueConst img);

/* `img`'s natural dimensions: SVG 2 §8.12 "Intrinsic sizing properties of SVG content" over the root's `width` and `height`
   attributes, as Chrome 159.0.8154.112 reads them for an image: a percentage, `auto` or no value is no dimension, a negative one
   is 0 and a style sheet's `width` counts for nothing; the ratio is the two dimensions', else the viewBox's. A viewBox under
   `preserveAspectRatio: none` gives none. */
ImageNaturalSize svg_image_natural_size(JSContext *ctx, JSValueConst img);

/* Under an entered layout job (core/layout/layout_job.h): `img` drawn at `w` by `h` CSS pixels on `pw` by `ph` device pixels, as non-premultiplied RGBA8, top row first: owned
   (free), and NULL where it is empty. */
uint8_t *svg_image_raster(JSContext *ctx, JSValueConst img, double w, double h, int pw, int ph);

#endif
