/* css-values-4 §3 "Combining Values" over computed values made of several components: lists of shadows, filters and positions,
 * pairs of lengths, basic shapes and the rest whose property definition says "by computed value". Two values combine where their
 * components do one by one (core/css/css_value_components.h), after the property's own rule for two lists of different lengths,
 * as Blink's ListInterpolationFunctions states them. */
#ifndef ENGINE_HOST_BROWSER_CORE_ANIMATION_CSS_COMPONENT_INTERPOLATION_H
#define ENGINE_HOST_BROWSER_CORE_ANIMATION_CSS_COMPONENT_INTERPOLATION_H

#include <stdbool.h>

#include "core/css/css_color.h"

/* Whether `property` is one of those. */
bool css_component_interpolation_has(const char *property);

/* The value a fraction `p` (any real number) of the way from `a` to `b`, two computed values of `property`, clamped to its range;
   NULL where the two do not combine. `current` is what `currentcolor` is. OWNED. */
char *css_component_interpolation_at(const char *property, const char *a, const char *b, double p, const CssColor *current);

#endif
