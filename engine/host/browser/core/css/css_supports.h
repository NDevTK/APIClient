/* css-conditional-3 §6 "Feature queries: the @supports rule", with css-conditional-5 §2 "Extensions to the @supports rule":
 * the <supports-condition> grammar and the boolean of each of its terms. Its callers are the author cascade,
 * CSSSupportsRule.matches, and CSS.supports(conditionText), which asks twice, the second time in parentheses.
 *
 * A term is true when this engine's own parser takes it (§6.1 "Definition of support"): a declaration kept, a selector with
 * nothing dropped, a font format or technology the font component uses. <general-enclosed> is false and not unknown, so
 * `not (frobnicate)` is true, unlike in a media query. The answer is a fact about this engine and so is never concolic. */
/*   <supports-condition> = not <supports-in-parens>
 *                        | <supports-in-parens> [ and <supports-in-parens> ]*
 *                        | <supports-in-parens> [ or <supports-in-parens> ]*
 *   <supports-in-parens> = ( <supports-condition> ) | <supports-feature> | <general-enclosed>
 *   <supports-feature>   = ( <declaration> ) | selector( <complex-selector> ) | font-tech( <font-tech> )
 *                        | font-format( <font-format> )
 *   <general-enclosed>   = [ <function-token> <any-value>? ) ] | [ ( <any-value>? ) ]
 *
 * `and` and `or` do not mix without parentheses. A keyword is an ident token, so `not(x)`, one function token, is a
 * <general-enclosed>. */
#ifndef ENGINE_HOST_BROWSER_CORE_CSS_CSS_SUPPORTS_H
#define ENGINE_HOST_BROWSER_CORE_CSS_CSS_SUPPORTS_H

#include <stdbool.h>
#include <stddef.h>

/* CSS Conditional §6's `<supports-condition>` over `text`, PARSED and EVALUATED in one pass.
 *
 * Returns FALSE when the text matches no production of the grammar — the at-rule is then invalid and CSS
 * Syntax drops it, contents included — and leaves `*matches` untouched. Returns TRUE otherwise, with
 * `*matches` set to §6's own boolean result for the condition.
 *
 * Evaluation does NOT short-circuit, and that is a parsing requirement rather than an oversight: every term of
 * an `and`/`or` chain has to be parsed for the rule to be valid at all, so `(display:none) or (!!!)` must be
 * refused whatever the first term answered. */
bool css_supports_condition(const char *text, size_t len, bool *matches);

#endif
