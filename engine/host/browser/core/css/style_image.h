/* The images a document's style names by url, Blink's StyleFetchedImage and ElementStyleResources: css-backgrounds-3 §2.3
 * "Image Sources: the background-image property"'s `<url>` layers, css-masking-1 §7.1 "Mask Image Source: the mask-image
 * property"'s, css-lists-3 §3.3 "Image Markers: the list-style-image property"'s and css-ui-4 §5.1.1's cursor images,
 * fetched when a style is resolved and drawn by core/paint/box_paint.c.
 *
 * A fetch is css-values-4 §4.5.4 "URL Processing Model"'s fetch a style resource, destination "image" and CORS mode
 * "no-cors", or "cors" with same-origin credentials for a mask's (css-masking-1 §3.4), which holds the document's load event. When it starts is Chrome 159's, measured: at the style change event
 * (core/animation/style_change_event.h), so at a frame, at a script's layout read and after DOMContentLoaded, of the values
 * then in force; for a rendered element whatever its size, place, visibility or opacity, and for its ::before or ::after
 * whose `content` is declared; not for `display: none`, its descendants, or a declaration that lost the cascade. One url is asked once
 * for the document's life.
 *
 * Named residual. Not covered: the urls of border-image-source and content, which
 * Chrome fetches at the same event. Next: each of those properties as its paint is built. Absence shows as: no request for a border's image. */
#ifndef ENGINE_HOST_BROWSER_CORE_CSS_STYLE_IMAGE_H
#define ENGINE_HOST_BROWSER_CORE_CSS_STYLE_IMAGE_H

#include <lexbor/dom/dom.h>

#include "quickjs.h"

/* Declared once per agent; the per-realm record is installed through realm.h's one list. */
void style_image_init(JSContext *ctx);
void style_image_install(JSContext *ctx);
void style_image_free(JSRuntime *rt);

/* The image a layer's computed value `item` draws in `ctx`'s document: itself, at 1 image pixel a CSS pixel, or the option an
   image-set() selects at the viewport's device pixel ratio, at `*dppx`. OWNED; NULL where it draws none. */
char *style_image_used(JSContext *ctx, const char *item, double *dppx);

/* The address of the image `item`, a computed <image> or `none`, draws in `ctx`'s document, with style_image_used's `*dppx`.
   OWNED; NULL where it names none. */
char *style_image_url(JSContext *ctx, const char *item, double *dppx);

/* The name a mask's image at the absolute `url` is recorded by, which the readers below take for one: what a mask asks for with
   CORS is another resource than what a background asks for. OWNED. */
char *style_image_mask_key(const char *url);

/* Where the resource at the absolute `url` stands in `ctx`'s document; one nothing asked for yet is loading. */
typedef enum { STYLE_IMAGE_LOADING, STYLE_IMAGE_FAILED, STYLE_IMAGE_LOADED } StyleImageState;
StyleImageState style_image_state(JSContext *ctx, const char *url);

/* Starts the fetch of each image the style of `el`, of its ::before and ::after and of the parts of its scroll bars names and the
   document has not asked for. Nothing where `el` is displayed as `none`; no ancestor of it is, which the style change event's walk
   knows, whose job and running flow it is called in with the ancestors' styles asked. False ("not yet") when a pseudo-element's
   style parked.
   Named residual. Not covered: an image a bar's part has under `:hover` or `:active` alone. Next diff builds: its fetch as the
   pointer comes to the part. Absence shows as: a part whose picture goes away under the pointer. */
bool style_image_load_pending(lxb_dom_element_t *el);

/* The image data (core/image/bitmap_image.h) of the resource at the absolute `url` in `ctx`'s document, owned, or
   JS_UNDEFINED while it loads, when it failed and when nothing asked for it. */
JSValue style_image_bitmap(JSContext *ctx, const char *url);

#endif
