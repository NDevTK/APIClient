/* css-counter-styles-3 §2.2 "Generating a Counter String" over the counter styles a page can name: the predefined
 * ones (§6 "Simple Predefined Counter Styles" and §7 "Complex Predefined Counter Styles") as Chrome 155.0.8059.84
 * defines them in its user-agent counter style map, and §4's anonymous symbols(). Blink's CounterStyle under its
 * own name. An author `@counter-style` rule does not reach this file (the residual at core/css/css_rule.c's
 * cascade walk), so a <counter-style-name> that names no predefined style is unknown, and §2.2's first step
 * makes it `decimal`. */
#ifndef ENGINE_HOST_BROWSER_CORE_CSS_COUNTER_STYLE_H
#define ENGINE_HOST_BROWSER_CORE_CSS_COUNTER_STYLE_H

#include <stdbool.h>

#include <lexbor/css/value.h>

/* The counter representation of `value` in the style `cs` names (lexbor's css-counter-styles-3 §5
   <counter-style>, never `none`, which counter() answers before asking): §2.2's steps, with the fallback, the
   negative sign and the pad, and without the prefix and suffix, which §2.2's note leaves to the marker. UTF-8,
   OWNED (free). */
char *counter_style_representation(const lxb_css_value_counter_style_t *cs, int value);

/* Whether `name` (lowercase) is one of the predefined counter styles, which §2.1 lowercases wherever a
   <counter-style-name> is parsed. */
bool counter_style_predefined(const char *name);

#endif
