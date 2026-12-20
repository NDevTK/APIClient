/* css-ui-4 §6.1 "Controlling content selection: the user-select property": its grammar and specified value.
 *
 * Where Chrome 155 and the text differ in what a page observes, this follows Chrome (measured in Chrome for
 * Testing 155.0.8059.84; the readings are in the commit that added this file): the grammar is `auto | text | none
 * | all`, refusing §6.1's `contain`; the property inherits, where §6.1 says "Inherited: no" and makes `auto`'s used
 * value read the parent's; and `-webkit-user-select` is a legacy name alias of it. */
#ifndef ENGINE_HOST_BROWSER_CORE_CSS_CSS_USER_SELECT_H
#define ENGINE_HOST_BROWSER_CORE_CSS_CSS_USER_SELECT_H

/* `value` (no CSS-wide keyword and no substitution function: the caller answers those first) against the
   grammar: the keyword lowercased, or NULL for a value outside it (page input, so the declaration is dropped).
   OWNED. */
char *css_user_select_specified(const char *value);

#endif
