/* CSS Transitions: the transitions a style change event starts, completes and cancels on an element, and CSS
 * Transitions Level 2 §6.1 "The CSSTransition interface".
 *
 * CSS Transitions Level 1 §3 "Starting of transitions" keeps, per element and longhand, a set of running and a
 * set of completed transitions and compares each property's before-change and after-change style; Level 2 §3
 * "Starting of transitions" gives a transition its owning element, §3.2 "The current transition generation" its
 * generation and CSS Transitions Level 2 §4.1 "Animation composite order" its order. An element's sets and its
 * before-change style are held on its wrapper, so every update is the running flow's own write.
 * A running transition's current value enters the cascade at the transition origin (Level 1 §4 "Application of
 * transitions"), except in the style change event's own after-change cascade. */
#ifndef ENGINE_HOST_BROWSER_CORE_ANIMATION_CSS_TRANSITIONS_H
#define ENGINE_HOST_BROWSER_CORE_ANIMATION_CSS_TRANSITIONS_H

#include <stdbool.h>

#include <lexbor/dom/dom.h>

#include "quickjs.h"

/* Declared by core/animation/animation.c's init, as part of its row. */
void css_transitions_init(JSContext *ctx);
void css_transitions_install(JSContext *ctx, JSValueConst global);
void css_transitions_free(JSRuntime *rt);

/* Level 1 §3's steps for `el` at a style change event: complete, cancel and start its transitions from its
   before-change style and its computed (after-change) values, then hold those as the next before-change style. */
void css_transitions_update(lxb_dom_element_t *el);
/* The same for an element inside one displayed as `none`, whose own style is not asked: its transitions are cancelled and
   it holds no before-change style. */
void css_transitions_update_unrendered(lxb_dom_element_t *el);

/* The removing steps for the element `element` (a wrapper, borrowed): it has no before-change style at the next
   event. Level 1 §3 asks only whether the element was in the document at the previous event; Chrome 155 drops
   the style of an element removed and inserted again before the next one, which starts no transition. */
void css_transitions_removing_steps(JSContext *ctx, JSValueConst element);

/* `el`'s running transitions as an array, which core/animation/effect_stack.h combines. OWNED. */
JSValue css_transitions_running(JSContext *ctx, lxb_dom_element_t *el);

/* Does `v` implement CSSTransition? */
bool css_transitions_is(JSContext *ctx, JSValueConst v);
/* Whether the last style change event found what `holder` (core/animation/animation_holder.h) holds the animations of rendered. */
bool css_transitions_found_rendered(JSContext *ctx, JSValueConst holder);
/* Level 2 §3: does `animation` have an owning element now? */
bool css_transitions_has_owning_element(JSContext *ctx, JSValueConst animation);
/* Level 2 §4.1: is `animation` ordered as a CSS transition with an owning element (or, canceled and not since
   played, by the owning element it was canceled off)? */
bool css_transitions_owned(JSContext *ctx, JSValueConst animation);
/* Level 2 §4.1's order between two such transitions: tree order of the owning elements, then transition
   generation, then the expanded property name by code point. Negative when `a` sorts first. */
int css_transitions_order(JSContext *ctx, JSValueConst a, JSValueConst b);

#endif
