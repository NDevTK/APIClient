/* css-transforms-1 §9 "Interpolation of Transforms" and css-transforms-2 §14 "Interpolation of primitives and derived transform
 * functions" over parsed
 * transform lists: the value between two lists, their sum and their accumulation, as Blink's TransformOperations::Blend, ::Add
 * and ::Accumulate compute them. `none` is the list of no functions.
 *
 * Named residual. Not covered: a pair whose lists stop matching at functions that hold a percentage, whose matrices wait for the
 * reference box, so it is not combined here and its value flips at the midpoint. Next diff builds: a transform function that
 * holds both lists and the progress, applied where the box is known (Blink's InterpolatedTransformOperation). Absence shows as:
 * `translateX(-50%) rotate(9deg)` animated to `scale(2)` jumping where Chrome moves. */
#ifndef ENGINE_HOST_BROWSER_CORE_CSS_CSS_TRANSFORM_INTERPOLATION_H
#define ENGINE_HOST_BROWSER_CORE_CSS_CSS_TRANSFORM_INTERPOLATION_H

#include <stdbool.h>

#include "core/css/css_transform_function.h"

/* The list a fraction `p` (any real number) of the way from `a` to `b`, whose storage the caller releases. False, with `out`
   empty, where the pair is not interpolable: a singular matrix, or the residual above. */
bool css_transform_list_interpolate(const CssTransformList *a, const CssTransformList *b, double p, CssTransformList *out);

/* css-transforms-2 §15 "Addition and accumulation of transform lists": `a` then `b`, as one list, and the two combined function
   by function. False as above for an accumulation. */
void css_transform_list_add(const CssTransformList *a, const CssTransformList *b, CssTransformList *out);
bool css_transform_list_accumulate(const CssTransformList *a, const CssTransformList *b, CssTransformList *out);

#endif
