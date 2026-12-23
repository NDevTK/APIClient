/* CSS Animations Level 1 §4 "Declaring Animations": the eight animation properties' grammars, §4.9's `animation`
 * shorthand that sets all eight, and their initial and computed values.
 *
 * The eight form a coordinating list property group with `animation-name` as its base (§4), so every value is a
 * comma-separated list and the shorthand's Nth `<single-animation>` gives every longhand its Nth item. None of
 * the eight is in lexbor's property registry, so this component is their only grammar; the `<time>` items are
 * core/css/css_time_value.h's and the `<easing-function>` items core/css/css_easing_function.h's. */
#ifndef ENGINE_HOST_BROWSER_CORE_CSS_CSS_ANIMATION_SHORTHAND_H
#define ENGINE_HOST_BROWSER_CORE_CSS_CSS_ANIMATION_SHORTHAND_H

#include <stdbool.h>

#include "core/css/css_math.h"

/* The longhands, in `<single-animation>`'s own order (§4.9), which is the order the shorthand serializes its
   terms in: duration, timing function, delay, iteration count, direction, fill mode, play state, name. */
#define CSS_ANIMATION_SHORTHAND_N 8
/* Those eight and then CSS Animations Level 2 §4.4 "The animation-composition property", which the shorthand leaves alone. */
#define CSS_ANIMATION_LONGHAND_N 9
extern const char *const CSS_ANIMATION_SHORTHAND_LONGHANDS[CSS_ANIMATION_LONGHAND_N];

/* §4.9's expansion: the value `animation: <value>` gives `longhand`, as that longhand's comma-separated list.
   NULL for a name §4.9 does not set and for a value outside its grammar (an invalid declaration). OWNED. */
char *css_animation_shorthand_component(const char *value, const char *longhand);
/* CSSOM §6.7.2's serialization of the shorthand from its eight longhands' values (indexed as the list above).
   NULL where the lists differ in length or one holds a CSS-wide keyword the others do not. OWNED. */
char *css_animation_shorthand_value(const char *const *values);
/* Is `longhand` one of the nine? */
bool css_animation_shorthand_validates_longhand(const char *longhand);
/* A declaration of one longhand, validated against its own `Value:` line and serialized; NULL when invalid.
   OWNED. */
char *css_animation_shorthand_longhand_value(const char *longhand, const char *value);
/* A longhand's `Initial:` line; NULL for a name that is not one of the nine. Static. */
const char *css_animation_shorthand_initial(const char *longhand);
/* A longhand's computed value from its specified value (consumed), math functions resolved through `res`:
   `animation-duration` and `animation-delay` are "list, each item a duration", serialized in seconds, and
   `animation-timing-function` its easing functions computed; the others are their specified lists. OWNED. */
char *css_animation_shorthand_computed(const CssMathResolver *res, const char *longhand, char *specified);

#endif
