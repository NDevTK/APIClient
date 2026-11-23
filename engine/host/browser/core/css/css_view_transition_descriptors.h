/* CSS View Transitions 2 §8.3.1 "The @view-transition rule"'s two descriptors: CSS View Transitions 2 §8.3.2
 * "The navigation descriptor" (`auto | none`) and the `types` descriptor of CSS View Transitions 2 §9.4
 * "Activating the transition type for cross-document view transitions" (`none | <view-transition-type>+`, a
 * `<view-transition-type>` being a `<custom-ident>` other than `none` that does not start with the string
 * "-ua-").
 *
 * A value outside a descriptor's grammar is ignored and leaves the rule valid (CSS View Transitions 2 §8.3.2:
 * "they do not make the @view-transition rule invalid"), so every false or NULL answer here is a dropped
 * declaration. */
#ifndef ENGINE_HOST_BROWSER_CORE_CSS_CSS_VIEW_TRANSITION_DESCRIPTORS_H
#define ENGINE_HOST_BROWSER_CORE_CSS_CSS_VIEW_TRANSITION_DESCRIPTORS_H

#include <stdbool.h>
#include <stddef.h>

/* Whether `name`, ASCII-lowercased by the caller, is one of the rule's two descriptors. */
bool css_view_transition_descriptor(const char *name);

/* The specified value of descriptor `name` over the page's own `value` span: `auto`/`none` for `navigation`,
   and for `types` either `none` or each type through CSSOM §2.1's "serialize an identifier", joined by single
   spaces. NULL for a value outside the grammar. Owned by the caller. */
char *css_view_transition_descriptor_value(const char *name, const char *value, size_t len);

/* A `types` value's list: each `<view-transition-type>` unescaped and case-preserved, and `n` 0 for `none`.
   `v` is owned. */
typedef struct {
    char   **v;
    unsigned n;
} CssViewTransitionTypes;

/* Parses `value` as the `types` grammar; false (and nothing allocated) for a value outside it. */
bool css_view_transition_types(const char *value, size_t len, CssViewTransitionTypes *out);
void css_view_transition_types_free(CssViewTransitionTypes *t);

#endif
