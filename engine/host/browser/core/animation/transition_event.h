/* CSS Transitions Level 1 §6.1 "Interface TransitionEvent", with CSS Transitions Level 2 §5.2 "Interface
 * TransitionEvent"'s `animation` member: the `transitionrun`, `transitionstart`, `transitionend` and
 * `transitioncancel` events a transition's owning element receives.
 * Named residual: Chrome 155's `pseudoTarget` attribute (css-pseudo-4's CSSPseudoElement, also absent from
 * AnimationEvent) is not installed. The next diff builds CSSPseudoElement and adds it to both events. Its absence
 * shows as `'pseudoTarget' in ev` reading false. */
#ifndef ENGINE_HOST_BROWSER_CORE_ANIMATION_TRANSITION_EVENT_H
#define ENGINE_HOST_BROWSER_CORE_ANIMATION_TRANSITION_EVENT_H

#include "quickjs.h"

/* Declared by core/animation/animation.c's init, as part of its row. */
void transition_event_init(JSContext *ctx);
void transition_event_install(JSContext *ctx, JSValueConst global);
void transition_event_free(JSRuntime *rt);

/* A trusted TransitionEvent of `type` about CSSTransition `animation`, `name` its transition property and `elapsed_s` its
   elapsedTime; bubbling and cancelable (Level 1 §6.2 "Types of TransitionEvent"). OWNED. */
JSValue transition_event_new(JSContext *ctx, const char *type, JSValueConst animation, JSValueConst name,
                             double elapsed_s);

#endif
