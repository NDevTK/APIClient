/* css-masking-1 "Appendix A: The deprecated clip property": `<rect()> | auto`, with
 * `rect( <top>, <right>, <bottom>, <left> )`, each `<length> | auto`, its specified and computed values and the
 * clipping region it gives an absolutely positioned box. The grammar a declaration is admitted by and the
 * computed value getComputedStyle reads are one parse.
 *
 * The appendix lets a user agent also admit space-separated offsets ("but not a combination"); Chrome 155 does,
 * and serializes either with commas (measured in Chrome for Testing 155.0.8059.84; the readings are in the
 * commit that added this file). */

#ifndef ENGINE_HOST_BROWSER_CORE_CSS_CSS_CLIP_H
#define ENGINE_HOST_BROWSER_CORE_CSS_CSS_CLIP_H

#include <stdbool.h>

#include "quickjs.h"
#include "core/css/css_length.h"

/* `value` (no CSS-wide keyword and no substitution function: the caller answers those first) against the
   grammar: `auto`, or `rect(` and the four offsets joined by ", ", each `auto` or its length as written (a
   unitless zero as `0px`, a math function simplified); NULL for a value outside it (page input, so the
   declaration is dropped). OWNED. */
char *css_clip_specified(const char *value);

/* The computed value of a specified value `css_clip_specified` produced ("as specified", with each length
   absolute, as Chrome 155 computes it). OWNED. */
char *css_clip_computed(JSContext *realm, const CssFontMetrics *font, const char *specified);

/* The clipping region of a box whose border box is `box` (x, y, width, height), for a specified or computed
   value this file produced, its lengths absolutized over `realm` and `font`: top and bottom offset from the
   border box's top edge, left and right from its left edge, an `auto` the border box's own edge. A region whose
   right is left of its left, or whose bottom is above its top, is empty and is answered with that extent zero.
   False for `auto`, which clips nothing. */
bool css_clip_region(JSContext *realm, const CssFontMetrics *font, const char *value, const CssPx box[4],
                     CssPx out[4]);

#endif
