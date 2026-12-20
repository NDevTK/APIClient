/* CSS Transitions Level 1 §2 "Transitions" and Level 2 §2.5 "The transition-behavior Property": the five longhands'
 * grammars, §2.6's `transition` shorthand, and their initial and computed values. The five are a coordinating list
 * group based on `transition-property`; none is in lexbor's registry. `<time>` items are core/css/css_time_value.h's
 * and `<easing-function>` items core/css/css_easing_function.h's.
 *
 * Chrome 155 is followed where the spec leaves it open (css22-chrome/tr2-chrome155.txt): a shorthand component goes
 * to the first unset of behavior, duration, timing function, delay and property admitting it; `none` is only a
 * whole property list; a supported property name is lowercased. The specified shorthand omits literal zero times,
 * `ease`, `all` and `normal` over the longest list (a zero duration is kept before a delay the duration's
 * grammar admits, so the text parses back to the same values); the computed one follows `transition-property`'s items.
 * Named residual: a property name the engine does not support keeps the case it was written in, where Chrome
 * lowercases every name it knows. The next diff lowercases every name of Chrome's property list. Its absence shows
 * as an uppercase name of a property this engine lacks reading back uppercase. */
#ifndef ENGINE_HOST_BROWSER_CORE_CSS_CSS_TRANSITION_SHORTHAND_H
#define ENGINE_HOST_BROWSER_CORE_CSS_CSS_TRANSITION_SHORTHAND_H

#include <stdbool.h>

#include "core/css/css_math.h"

/* The longhands, in `<single-transition>`'s serialization order: property, duration, timing function, delay,
   behavior. */
#define CSS_TRANSITION_SHORTHAND_N 5
extern const char *const CSS_TRANSITION_SHORTHAND_LONGHANDS[CSS_TRANSITION_SHORTHAND_N];

/* §2.6's expansion: the value `transition: <value>` gives `longhand`, as that longhand's list. NULL for a name §2.6
   does not set and for a value outside its grammar. OWNED. */
char *css_transition_shorthand_component(const char *value, const char *longhand);
/* The specified shorthand from its five longhands' specified values (indexed as the list above). NULL where one
   holds a CSS-wide keyword the others do not. OWNED. */
char *css_transition_shorthand_value(const char *const *values);
/* The computed shorthand from its five longhands' computed values. OWNED. */
char *css_transition_shorthand_resolved(const char *const *values);
/* Is `longhand` one of the five? */
bool css_transition_shorthand_validates_longhand(const char *longhand);
/* A declaration of one longhand, validated against its own `Value:` line and serialized; NULL when invalid. OWNED. */
char *css_transition_shorthand_longhand_value(const char *longhand, const char *value);
/* A longhand's `Initial:` line; NULL for a name that is not one of the five. Static. */
const char *css_transition_shorthand_initial(const char *longhand);
/* A longhand's computed value from its specified value (consumed), math functions resolved through `res`: the
   durations and delays in seconds (a duration clamped to zero), the easing functions computed, the property and
   behavior lists as specified. OWNED. */
char *css_transition_shorthand_computed(const CssMathResolver *res, const char *longhand, char *specified);

#endif
