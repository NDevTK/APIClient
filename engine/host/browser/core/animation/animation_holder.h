/* Where an element's animations are held, and those of its ::before and ::after, which are elements in no tree
 * (core/dom/pseudo_element.h): the element's wrapper holds its own, and an object the wrapper holds under the pseudo-element's name
 * holds the pseudo-element's. CSS Animations, CSS Transitions and core/animation/element_animations.h each keep their lists on it
 * under a key of their own.
 *
 * Named residual. Not covered: ::marker and the other pseudo-elements. Next diff builds: their styles in the style change event's
 * walk. Absence shows as: `li::marker { transition: color 1s }` changing its colour at once. */
#ifndef ENGINE_HOST_BROWSER_CORE_ANIMATION_ANIMATION_HOLDER_H
#define ENGINE_HOST_BROWSER_CORE_ANIMATION_ANIMATION_HOLDER_H

#include <stdbool.h>

#include <lexbor/dom/dom.h>

#include "quickjs.h"

void animation_holder_init(JSContext *ctx);
void animation_holder_free(JSRuntime *rt);

/* The holder of `el`, an element or a pseudo-element record: undefined where nothing made one. `animation_holder` makes it. OWNED. */
JSValue animation_holder_peek(JSContext *ctx, lxb_dom_element_t *el);
JSValue animation_holder(JSContext *ctx, lxb_dom_element_t *el);
/* The same for the pseudo-element `pseudo` ("::before", or null for none) of the element whose wrapper is `wrap`, made where `make`.
   OWNED. */
JSValue animation_holder_for(JSContext *ctx, JSValueConst wrap, JSValueConst pseudo, bool make);
/* Whether a pseudo-element of the element `el` has a holder. */
bool animation_holder_any_pseudo(lxb_dom_element_t *el);

/* Web Animations Level 1 §4.6.7's effect target as its two parts: the wrapper of `el`, or of what `el` is a pseudo-element of, and
   the pseudo-element's name or null. OWNED. */
JSValue animation_holder_element(JSContext *ctx, lxb_dom_element_t *el);
JSValue animation_holder_pseudo(JSContext *ctx, const lxb_dom_element_t *el);

/* The pseudo-element the owning element of `animation` is, as a TransitionEvent's or AnimationEvent's `pseudoElement` says it: the
   empty string for none. The owner of a CSS animation or transition is set with animation_holder_own. OWNED. */
JSValue animation_holder_owner_pseudo(JSContext *ctx, JSValueConst animation);
void animation_holder_own(JSContext *ctx, JSValueConst animation, lxb_dom_element_t *el);

/* CSS Animations Level 2 §2.2's place of a pseudo-element among those of one element: "element, ::marker, ::before, any other
   pseudo-elements ..., ::after". `a` and `b` are names or null; negative where `a` is first. */
int animation_holder_pseudo_order(JSContext *ctx, JSValueConst a, JSValueConst b);

#endif
