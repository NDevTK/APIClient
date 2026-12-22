/* css-images-4 §2.4 "Resolution/Type Negotiation: the image-set() notation":
 *     image-set() = image-set( <image-set-option># )
 *     <image-set-option> = [ <image> | <string> ] [ <resolution> || type(<string>) ]?
 * read over its text, as the other arms of <image> are (core/css/css_image.h), with `-webkit-image-set` its alias. */
#ifndef ENGINE_HOST_BROWSER_CORE_CSS_CSS_IMAGE_SET_H
#define ENGINE_HOST_BROWSER_CORE_CSS_CSS_IMAGE_SET_H

#include <stdbool.h>
#include <stddef.h>

/* One option. A bare string is its `url()`; an absent resolution is 1dppx and an absent type NULL. */
typedef struct {
    char  *image;    /* owned */
    double dppx;
    char  *type;     /* the MIME type's string, decoded, owned */
} CssImageSetOption;

typedef struct { CssImageSetOption *v; size_t n; } CssImageSet;

/* The notation `text`, one component value, into `*out` (css_image_set_free). False where it is outside the grammar: no
   option, an option that is `none` or another image-set(), a negative resolution. */
bool css_image_set_parse(const char *text, size_t len, CssImageSet *out);
void css_image_set_free(CssImageSet *s);

/* The option used at `dppx` device pixels a CSS pixel: of those whose type Chrome 159 can decode, the least resolution not
   under `dppx`, else the greatest there is, the first of equals (measured at 1, 1.25, 1.5, 2, 2.5 and 4). NULL for none. */
const CssImageSetOption *css_image_set_select(const CssImageSet *s, double dppx);

#endif
