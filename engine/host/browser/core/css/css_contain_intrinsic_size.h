/* css-sizing-4 §5.1 "Overriding Contained Intrinsic Sizes: the contain-intrinsic-* properties"' grammar: one axis'
 * `auto? [ none | <length [0,∞]> ]`, physical or flow-relative, and the shorthand's two. core/layout/containment.h's used values
 * are what layout reads. */
#ifndef ENGINE_HOST_BROWSER_CORE_CSS_CSS_CONTAIN_INTRINSIC_SIZE_H
#define ENGINE_HOST_BROWSER_CORE_CSS_CSS_CONTAIN_INTRINSIC_SIZE_H

#include <stdbool.h>

#include <lexbor/css/value.h>   /* lxb_css_number_form_t */

/* Is `longhand` one of the four? */
bool css_contain_intrinsic_is(const char *longhand);

/* The specified values of the one axis or, where `axes` is 2, of the one or two `value` gives into `out`, the second the first's
   where it is omitted; each OWNED, and none given where false: `value` is outside the grammar. A CSS-wide keyword is outside
   it. */
bool css_contain_intrinsic_specified(const char *value, int axes, lxb_css_number_form_t form, char *out[2]);

#endif
