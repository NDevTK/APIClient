/* CSS Cascade 6 §3.5 "Scoping Styles: the @scope rule" as the selector matcher asks it: one `@scope` rule's
 * scoping roots and limits for an element (§3.5.4 "Identifying Scoping Roots and Limits"), the `:scope` a
 * scoped style rule's selector matches against (§3.5.1 "Effects of @scope"), and the scope proximity §3.1
 * "Cascade Sorting Order" sorts by.
 *
 * A scope holds its two selector lists already resolved against their nesting context by the author cascade's
 * walk (core/css/css_rule.h): every `&` replaced and every relative selector absolutized, so `:scope` is the only
 * reference left to a root, and the matcher binds it. A nested `@scope` holds its outer one: §3.5.5 "Scope
 * Nesting" makes the inner rule's roots elements in an outer scope, matched with that scope's root as `:scope`.
 *
 * Roots are found per element from its parent's, as Blink's scope activations are, in frames for the element asked last and
 * its ancestors, which hold while no input of the cascade is written. */
#ifndef ENGINE_HOST_BROWSER_CORE_CSS_CSS_SCOPE_H
#define ENGINE_HOST_BROWSER_CORE_CSS_CSS_SCOPE_H

#include <stdbool.h>
#include <stdint.h>
#include <lexbor/dom/dom.h>
#include "core/dom/selector_match.h"

typedef struct CssScope CssScope;

/* A scope over `start` and `end`, resolved selector list texts (NULL for none: §3.5.4's implicit root, and no
   limits), nested in `up` (borrowed; it outlives this one). NULL when either text is not a selector list, which
   a nesting context can make of a prelude that parsed: such a scope has no root. Owned by the caller. */
CssScope *css_scope_new(const char *start, const char *end, const CssScope *up);
void css_scope_free(CssScope *s);

typedef enum { CSS_SCOPE_MISS, CSS_SCOPE_HIT, CSS_SCOPE_UNDETERMINED } CssScopeMatch;

/* The scopes the elements of one ancestor chain are in, by the `@scope` rules asked of them. The cascade record owns it: no
   frame outlives a write to the tree, a sheet or an element's state, nor a CssScope it was asked. */
typedef struct CssScopeFrames CssScopeFrames;
CssScopeFrames *css_scope_frames_new(void);
void css_scope_frames_free(CssScopeFrames *f);

/* Does `el` (its pseudo-element `pseudo`, or itself for _UNDEF) match the scoped style rule `list` under `s`: is
   there a scoping root `el` is in scope of under which `list` matches it with that root as `:scope`? Roots and
   limits are elements, so a pseudo-element is in the scopes its originating element is in. On a hit, `*spec` is the matched specificity and
   `*proximity` the generations from the nearest such root to `el` (§3.1's Scope Proximity). `implicit` is the
   root §3.5.4 names for a rule with no `<scope-start>` in this sheet, or NULL where it names none.
   `u` is selector_match_node's: NULL for a caller that cannot fork, and on UNDETERMINED it holds the predicate
   to fork on, none of the out values being set. */
CssScopeMatch css_scope_match(CssScopeFrames *f, const CssScope *s, lxb_dom_element_t *el, lxb_css_selector_pseudo_element_id_t pseudo,
                              const lxb_dom_node_t *implicit, const lxb_css_selector_list_t *list,
                              lxb_css_selector_specificity_t *spec, uint32_t *proximity, SelectorUndet *u);

#endif
