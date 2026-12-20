/* Pointer Events 4 §7.1 "The touch-action CSS property": its grammar, specified value and computed value.
 *
 * Where Chrome 155 and the text differ in what a page observes, this follows Chrome (measured in Chrome for
 * Testing 155.0.8059.84; the readings are in the commit that added this file): the grammar admits a
 * `pinch-zoom` term beside the two pan terms, which §7.1's `Value:` line does not name; a value of several terms
 * is specified in the order horizontal pan, vertical pan, `pinch-zoom`, whatever order the page wrote; and
 * `pan-x pan-y pinch-zoom` computes to `manipulation`. There is no `-ms-` alias. */
#ifndef ENGINE_HOST_BROWSER_CORE_CSS_CSS_TOUCH_ACTION_H
#define ENGINE_HOST_BROWSER_CORE_CSS_CSS_TOUCH_ACTION_H

/* `value` (no CSS-wide keyword and no substitution function: the caller answers those first) against the
   grammar: the terms lowercased in that order, or NULL for a value outside it (page input, so the declaration is
   dropped). OWNED. */
char *css_touch_action_specified(const char *value);

/* The computed value of a specified value this component wrote. OWNED. */
char *css_touch_action_computed(const char *specified);

#endif
