/* What an `img` shows whose image did not come: HTML §15.4.2 "Images" as Blink's HTMLImageFallbackHelper builds it (Chrome
 * 159.0.8154.112 measured). A text is the content of an inline block, behind the room of the 16 by 16 icon Chrome shows; without one the box
 * is that icon's. `width` and `height` apply to neither where `display` is `inline`, but to the box of an image that has both.
 * Named residual. Not covered: the icon, the grey border of a box with both sizes and the text a quirks mode document shows in it.
 * Next diff builds: them in core/paint/box_paint.c. Absence shows as: nothing but the alt text where an image is missing. */
#ifndef ENGINE_HOST_BROWSER_CORE_LAYOUT_IMAGE_FALLBACK_H
#define ENGINE_HOST_BROWSER_CORE_LAYOUT_IMAGE_FALLBACK_H

#include <stddef.h>

#include <lexbor/dom/dom.h>

#include "core/css/css_computed_value.h"

typedef enum {
    IMAGE_FALLBACK_NONE = 0,   /* the image is there, or may come yet, or the element is no `img` */
    IMAGE_FALLBACK_SIZED,      /* a replaced box of the size it is given */
    IMAGE_FALLBACK_EMPTY,      /* "represents nothing" */
    IMAGE_FALLBACK_ICON,
    IMAGE_FALLBACK_TEXT
} ImageFallback;
#define IMAGE_FALLBACK_ICON_PX 16.0

/* Reads the element's own `width`, `height` and `aspect-ratio`, so css_computed_length asks it of an `img` alone. */
ImageFallback image_fallback_of(lxb_dom_element_t *el);
/* The `*len` bytes of the text IMAGE_FALLBACK_TEXT shows, the `alt` or without one the `title`. Borrowed. */
const lxb_char_t *image_fallback_text(lxb_dom_element_t *el, size_t *len);
/* `el`'s `text-indent` with the icon's room before its text. */
CssTextIndent image_fallback_text_indent(lxb_dom_element_t *el);

#endif
