/* css-values-4 §7.2 "Duration Units: the <time> type and s, ms units" as one item of a `<time>` list: the
 * animation and transition duration and delay longhands. Specified serialization keeps the unit (lowercased) and
 * writes the number in CSSOM's form; a math function is simplified with what is known before computed-value
 * time (`calc(1s * 2)` is `calc(2s)`). The computed value is the time in seconds, its canonical unit. */
#ifndef ENGINE_HOST_BROWSER_CORE_CSS_CSS_TIME_VALUE_H
#define ENGINE_HOST_BROWSER_CORE_CSS_CSS_TIME_VALUE_H

#include <stdbool.h>
#include <stddef.h>

#include "core/css/css_math.h"

/* `w`/`n` (one component value) as a specified `<time>`, serialized; NULL where it is not one. With
   `non_negative`, a literal below zero is refused (`<time [0s,∞]>`); a math function is clamped when computed
   instead, css-values-4 §10.12 "Range Checking". OWNED. */
char *css_time_value_specified(const char *w, size_t n, bool non_negative);
/* Is a specified item this component serialized a literal zero (`0s`, `0ms`), not a math function? */
bool css_time_value_literal_zero(const char *specified);
/* A specified item's computed value in seconds, a math function resolved through `res` (the element's
   resolver) and, with `non_negative`, clamped to zero. */
double css_time_value_computed_s(const CssMathResolver *res, const char *specified, bool non_negative);
/* A computed item (`<number>s`) in milliseconds. False for text that is not one. */
bool css_time_value_ms(const char *computed, double *ms);

#endif
