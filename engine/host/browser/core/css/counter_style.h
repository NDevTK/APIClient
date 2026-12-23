/* css-counter-styles-3 §2.2 "Generating a Counter String" over the counter styles a page can name: the predefined
 * ones (§6 "Simple Predefined Counter Styles" and §7 "Complex Predefined Counter Styles") as Chrome 155.0.8059.84
 * defines them in its user-agent counter style map, the author's (§3 "Defining Custom Counter Styles: the
 * @counter-style rule", collected by core/css/css_author_sheets.h per tree root) and §4's anonymous symbols().
 * Blink's CounterStyle and CounterStyleMap under their own names. A name no style has is unknown, and §2.2's first
 * step makes it `decimal`. */
#ifndef ENGINE_HOST_BROWSER_CORE_CSS_COUNTER_STYLE_H
#define ENGINE_HOST_BROWSER_CORE_CSS_COUNTER_STYLE_H

#include <stdbool.h>

#include <lexbor/css/value.h>
#include <lexbor/dom/dom.h>

/* The counter representation of `value` in the style `cs` names (lexbor's css-counter-styles-3 §5
   <counter-style>, never `none`, which counter() answers before asking): §2.2's steps, with the fallback, the
   negative sign and the pad, and without the prefix and suffix, which §2.2's note leaves to the marker. A name
   resolves in the tree scope of `scope` (an element or pseudo-element being laid out) and then outward. UTF-8,
   OWNED (free). */
char *counter_style_representation(lxb_dom_node_t *scope, const lxb_css_value_counter_style_t *cs, int value);
/* The same between the style's §3.3 prefix and §3.4 suffix: css-lists-3 §3.4's marker string. OWNED (free). */
char *counter_style_marker_string(lxb_dom_node_t *scope, const lxb_css_value_counter_style_t *cs, int value);

/* Whether `name` (lowercase) is one of the predefined counter styles, which §2.1 lowercases wherever a
   <counter-style-name> is parsed. */
bool counter_style_predefined(const char *name);

#endif
