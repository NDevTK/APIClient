/* css-sizing-4 §4.1 "Preferred Aspect Ratios: the aspect-ratio property": `auto || <ratio>`, its specified value
 * and its computed value ("specified keyword or a pair of numbers"), where css-values-4 §5.7 "Ratios: the <ratio>
 * type" is `<number [0,∞]> [ / <number [0,∞]> ]?`.
 *
 * Where Chrome 155 and the text differ in what a page observes, this follows Chrome (measured in Chrome for
 * Testing 155.0.8059.84; the readings are in the commit that added this file): `auto` is written first whatever
 * order the page wrote, an omitted second number is written as `/ 1` in the specified value too, and a math
 * function keeps its specified form (`calc(2) / 1`) until the computed value, which clamps it to [0,∞], and a
 * computed number is a float, 0 at or below 8 * FLT_EPSILON. */
#ifndef ENGINE_HOST_BROWSER_CORE_CSS_CSS_ASPECT_RATIO_H
#define ENGINE_HOST_BROWSER_CORE_CSS_CSS_ASPECT_RATIO_H

#include <stdbool.h>

#include "quickjs.h"

#include "core/css/css_length.h"

/* `value` (no CSS-wide keyword and no substitution function: the caller answers those first) against the
   grammar: `auto`, `A / B` or `auto A / B`, or NULL for a value outside it (page input, so the declaration is
   dropped). OWNED. */
char *css_aspect_ratio_specified(const char *value);

/* The computed value of a specified value this component wrote: each math function evaluated as a `<number>`, and
   each number as Chrome holds it. `realm` and `font` absolutize a math function's
   `<length>` leaves and are read only when `specified` holds one. OWNED. */
char *css_aspect_ratio_computed(const char *specified, JSContext *realm, const CssFontMetrics *font);

/* css-sizing-4 §4.1's preferred aspect ratio named by a computed value this component wrote: TRUE with `*ratio`
   its width over its height when it holds a `<ratio>` that is not degenerate (css-values-4 §5.7: "If either
   number in the <ratio> is 0 or infinite, it represents a degenerate ratio"), and `*with_auto` whether `auto`
   is beside it, which makes a replaced element's natural ratio win and sizes through the content box. FALSE for
   `auto` alone and for a degenerate ratio, for which css-sizing-4 §4.1 says "the property instead behaves as
   auto". */
bool css_aspect_ratio_preferred(const char *computed, bool *with_auto, double *ratio);

#endif
