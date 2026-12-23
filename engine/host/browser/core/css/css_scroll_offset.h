/* css-scroll-snap-1's offsets, their grammar: the longhands of §4.2 "Scroll Snapport: the scroll-padding property"
 * (`auto | <length-percentage [0,∞]>`) and of §5.1 "Scroll Snapping Area: the scroll-margin property" (`<length>`), physical
 * and flow-relative. core/css/css_shorthand.c owns their shorthands and core/dom/element_scrolling.c applies them. */
#ifndef ENGINE_HOST_BROWSER_CORE_CSS_CSS_SCROLL_OFFSET_H
#define ENGINE_HOST_BROWSER_CORE_CSS_CSS_SCROLL_OFFSET_H

#include <stdbool.h>
#include <stddef.h>

#include <lexbor/css/value.h>   /* lxb_css_number_form_t */

/* Is `longhand` one of the sixteen? */
bool css_scroll_offset_is(const char *longhand);

/* One component value `w` (`n` bytes) as `longhand`'s specified value, numbers in `form`, or NULL where its grammar refuses it. A CSS-wide
   keyword is not a component. Owned by the caller. */
char *css_scroll_offset_component(const char *longhand, const char *w, size_t n, lxb_css_number_form_t form);

#endif
