/* css-values-4 §3 "Combining Values: Interpolation, Addition, and Accumulation" over computed values, as CSS
 * Transitions asks it: whether a pair of a property's computed values can be interpolated (CSS Transitions Level 1
 * §3 "Starting of transitions"' "transitionable"), and the value at a progress.
 *
 * A value is the computed value's text as css_transitions.c records it: a length as css_length_serialize writes
 * it, a colour as css_color_serialize_computed does, a number as CSSOM serializes it. Each property has one
 * interpolation type, as Chrome's CSSInterpolationTypesMap gives it one per property, and a pair interpolates
 * when both values are of a shape that type merges.
 *
 * Where Chrome 155 differs from the text, this follows Chrome (Chrome for Testing 155.0.8059.84, the readings in
 * the commit that added this file): `visibility` interpolates when either value is `visible`, where css-display-4
 * §6 "Invisibility: the visibility property" says discrete. */
#ifndef ENGINE_HOST_BROWSER_CORE_ANIMATION_CSS_INTERPOLATION_H
#define ENGINE_HOST_BROWSER_CORE_ANIMATION_CSS_INTERPOLATION_H

#include <stdbool.h>
#include <stddef.h>

#include "quickjs.h"
#include "core/css/css_color.h"

/* Is `property` (a longhand) one Chrome 155 interpolates at all? */
bool css_interpolation_property_interpolable(const char *property);

/* The `i`th property css_interpolation_property_interpolable answers true for, by code point; NULL past the
   last. */
const char *css_interpolation_property_at(size_t i);
/* The 64-bit words a set of those properties by index takes. */
#define CSS_INTERPOLATION_WORDS 3
/* The `i` css_interpolation_property_at answers `property` for, or -1 for a property it does not list. */
int css_interpolation_property_index(const char *property);

/* Do computed values `a` and `b` of `property` interpolate, per its type? False for a property that does not. `realm` is the one
   of the document they were computed in, in every entry below. */
bool css_interpolation_merges(JSContext *realm, const char *property, const char *a, const char *b);

/* `a` to `b` interpolated at progress `p` (any real number), then css-values-4 §3.1 "Range Checking"'s clamp to
   the property's range, which is the final result for a caller with no addition or accumulation. `current` is
   the element's used `color`, which `currentcolor` interpolates as (NULL for a property that is not a colour).
   The pair must merge. OWNED. */
char *css_interpolation_at(JSContext *realm, const char *property, const char *a, const char *b, double p,
                           const CssColor *current);

/* CSS Color 4 §13 "Color Interpolation" of two colours' text, as every colour in a value combines; NULL where one is no colour.
   OWNED. */
char *css_interpolation_color_at(const char *a, const char *b, double p, const CssColor *current);

/* css-values-4 §3's addition of `v` onto the value `under` below it, or with `accumulates` its accumulation: no range is applied,
   which the interpolation of the result does. NULL where the pair has no sum, whose result is `v`. OWNED. */
char *css_interpolation_add(JSContext *realm, const char *property, const char *under, const char *v, bool accumulates);

#endif
