/* CSS Transitions: the transitions a style change event starts, completes and cancels on an element, and CSS
 * Transitions Level 2 §6.1 "The CSSTransition interface".
 *
 * CSS Transitions Level 1 §3 "Starting of transitions" keeps, per element and longhand, a set of running and a
 * set of completed transitions and compares each property's before-change and after-change style; Level 2 §3
 * "Starting of transitions" gives a transition its owning element, §3.2 "The current transition generation" its
 * generation and CSS Transitions Level 2 §4.1 "Animation composite order" its order. An element's sets and its
 * before-change values are held on its wrapper, so every update is the running flow's own write.
 * Named residual. Not covered: a transition's effect on computed values (Level 1 §4 "Application of transitions"),
 * the current value a reversal starts from (§3.1), and the transition events (Level 2 §5.1); each needs
 * css-values-4 §3 "Combining Values" interpolation or the frame hook this file does not have yet. Next diff: the
 * §5.1 event dispatch beside css_animations_frame_events. Its absence shows as an element with a running
 * CSSTransition whose computed value is already the end value, and as no `transitionrun` reaching a listener. */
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
   before-change values and its computed (after-change) values, then record those as the next before-change. */
void css_transitions_update(lxb_dom_element_t *el);

/* Does `v` implement CSSTransition? */
bool css_transitions_is(JSContext *ctx, JSValueConst v);
/* Level 2 §3: does `animation` have an owning element now? */
bool css_transitions_has_owning_element(JSContext *ctx, JSValueConst animation);
/* Level 2 §4.1: is `animation` ordered as a CSS transition with an owning element (or, canceled and not since
   played, by the owning element it was canceled off)? */
bool css_transitions_owned(JSContext *ctx, JSValueConst animation);
/* Level 2 §4.1's order between two such transitions: tree order of the owning elements, then transition
   generation, then the expanded property name by code point. Negative when `a` sorts first. */
int css_transitions_order(JSContext *ctx, JSValueConst a, JSValueConst b);

#endif
