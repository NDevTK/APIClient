/* The two scroll bar properties whose values are no single keyword or colour: css-scrollbars-1 §2 "Scrollbar Colors: the
 * scrollbar-color property" and css-overflow-3 §5.2 "Reserving space for the scrollbar: the scrollbar-gutter property". */
#ifndef ENGINE_HOST_BROWSER_CORE_CSS_CSS_SCROLLBAR_H
#define ENGINE_HOST_BROWSER_CORE_CSS_CSS_SCROLLBAR_H

#include <stdbool.h>

#include "core/css/css_color.h"
#include "core/css/css_color_scheme.h"

/* `value` (no CSS-wide keyword and no substitution function: the caller answers those first) against
   `auto | <color>{2}`: each colour's specified serialization, or NULL for a value outside it. OWNED. */
char *css_scrollbar_color_specified(const char *value);

/* The computed value of a specified value `css_scrollbar_color_specified` wrote: `auto`, or each colour computed, where
   `currentcolor` stays the keyword and one inside a function is `current`, the element's used `color`, or NULL where the value
   names none. OWNED.
   Named residual. Not covered: a function over `currentcolor` inherited by an element of another colour. Next diff builds: the
   computed form of such a function in core/css/css_color.h, which core/css/css_shadow.c needs too. Absence shows as: a child
   whose scroll bars are mixed of its parent's `color`. */
char *css_scrollbar_color_computed(CssColorScheme scheme, const CssColor *current, const char *specified);
bool css_scrollbar_color_names_current(const char *value);

/* The used colours of a computed value, `out[0]` the thumb's and `out[1]` the track's; false for `auto`, which names none.
   `css_scrollbar_color_resolved` is their text, CSSOM §9's resolved value. OWNED. */
bool css_scrollbar_color_used(const char *computed, const CssColor *current, CssColor out[2]);
char *css_scrollbar_color_resolved(const char *computed, const CssColor *current);

/* `value` against `auto | stable && both-edges?`: the keywords in that order, or NULL for a value outside it. A static string. */
const char *css_scrollbar_gutter_specified(const char *value);

#endif
