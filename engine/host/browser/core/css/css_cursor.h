/* css-ui-4 §5.1.1 "Styling the Cursor: the cursor property": `[<cursor-image>,]* <cursor-predefined>`, its
 * specified serialization and its computed value. The grammar a declaration is admitted by and the computed
 * value getComputedStyle reads are one parse.
 *
 * Where Chrome 155 and the text differ in what a page observes, this follows Chrome (measured in Chrome for
 * Testing 155.0.8059.84; the readings are in the commit that added this file): a hotspot `<number>` is truncated
 * toward zero when parsed, a math function's hotspot is its value when parsed (one with a relative length makes
 * the value invalid), and `-webkit-grab`, `-webkit-grabbing`,
 * `-webkit-zoom-in` and `-webkit-zoom-out` are admitted, serialized as written and computed as their unprefixed
 * keyword, and a `<cursor-image>` may be light-dark() over two urls. */

#ifndef ENGINE_HOST_BROWSER_CORE_CSS_CSS_CURSOR_H
#define ENGINE_HOST_BROWSER_CORE_CSS_CSS_CURSOR_H

#include <stdbool.h>

#include "core/css/css_color_scheme.h"

/* `value` (no CSS-wide keyword and no substitution function: the caller answers those first) against the
   grammar: each `<cursor-image>` as `url("…")` with its hotspot, then the keyword lowercased, joined by ", ";
   NULL for a value outside it (page input, so the declaration is dropped). OWNED. */
char *css_cursor_specified(const char *value);

/* The computed value of a specified value `css_cursor_specified` produced: a light-dark() as the url `scheme`
   (the element's used color scheme) picks, and a prefixed keyword as its unprefixed one. OWNED; `specified` is
   the caller's. */
char *css_cursor_computed(const char *specified, CssColorScheme scheme);

/* One <cursor-image> of a computed value. */
typedef struct {
    char *item;   /* its `url("…")`, owned by the caller */
    int   x, y;   /* its hot spot, the first pixel where the value gives none */
} CssCursorImage;

/* The next <cursor-image> of the computed value at `*at` (css_cursor_computed's), which it moves past it: false, with `*at` at
   the keyword that ends the value, once there is none. */
bool css_cursor_next_image(const char **at, CssCursorImage *out);

#endif
