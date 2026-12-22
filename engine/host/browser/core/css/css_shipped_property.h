/* The CSS property names the followed Chrome ships to authors, so that a declaration of a name outside this engine's
 * supported CSS properties (CSSOM §2 "Terminology") is told apart: a name Chrome ships is a property this engine
 * has not built, and a name it does not know is CSS 2.1 §4.2's unknown property, which a parser ignores. */
#ifndef ENGINE_HOST_BROWSER_CORE_CSS_CSS_SHIPPED_PROPERTY_H
#define ENGINE_HOST_BROWSER_CORE_CSS_CSS_SHIPPED_PROPERTY_H

#include <stdbool.h>

/* Is `name` (ASCII case-insensitive, as property names are) a property, a shorthand or a legacy alias the
   followed Chrome parses in an author style sheet? */
bool css_shipped_property_is(const char *name);

#endif
