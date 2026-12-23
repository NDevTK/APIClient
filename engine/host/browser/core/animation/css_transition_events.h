/* CSS Transitions Level 2 §5.1 "Event dispatch": the TransitionEvents a CSSTransition's changes of phase queue at its owning
 * element, for core/animation/document_animations.h to dispatch at Web Animations §4.4's update animations and send events. */
#ifndef ENGINE_HOST_BROWSER_CORE_ANIMATION_CSS_TRANSITION_EVENTS_H
#define ENGINE_HOST_BROWSER_CORE_ANIMATION_CSS_TRANSITION_EVENTS_H

#include "quickjs.h"

/* Each new animation frame's comparison of `animation`'s phase with its last frame's, once no pending task is left; nothing
   for an animation that is no CSSTransition or has no owning element. */
void css_transitions_frame_events(JSContext *ctx, JSValueConst animation);

/* The same for one about to be cancelled off its owning element: `transitioncancel` where it is neither idle nor after. */
void css_transitions_cancel_event(JSContext *ctx, JSValueConst animation);

#endif
