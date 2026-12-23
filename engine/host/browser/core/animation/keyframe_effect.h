/* Web Animations Level 1 §6.5 "The AnimationEffect interface" and §6.6 "The KeyframeEffect interface".
 *
 * An effect is a record on a null-prototype object, which an Animation holds as its associated effect (core/animation/animation.h)
 * whether or not a page ever asked for its object: `duration`, `autoDuration`, `delay`, `endDelay`, `iterations`,
 * `iterationStart`, `direction`, `fill` and `easing` are its timing (§4.6), `target`, `pseudo` and `composite` §6.6's attributes,
 * `frames` its keyframes as core/animation/effect_stack.h reads them, `given` the same as a page declared them (absent where CSS
 * did), `animation` the animation it is associated with and `object` its KeyframeEffect, once one was made.
 *
 * Named residual. Not covered: getKeyframes() of a CSS animation answers the declared values, where CSS Animations Level 2 §3
 * has computed ones and a keyframe at each end holding every property. Next diff builds: those, read through the effect stack's
 * subjects. Absence shows as: `getKeyframes()` of `@keyframes x { to { width: 1em } }` saying `1em` where Chrome says `16px`. */
#ifndef ENGINE_HOST_BROWSER_CORE_ANIMATION_KEYFRAME_EFFECT_H
#define ENGINE_HOST_BROWSER_CORE_ANIMATION_KEYFRAME_EFFECT_H

#include <stdbool.h>

#include "quickjs.h"

void keyframe_effect_init(JSContext *ctx);
void keyframe_effect_install(JSContext *ctx, JSValueConst global);
void keyframe_effect_free(JSRuntime *rt);

/* Does `v` implement AnimationEffect? */
bool keyframe_effect_is(JSContext *ctx, JSValueConst v);
/* The record of the KeyframeEffect `v`, and the one KeyframeEffect of the record `effect`. OWNED. */
JSValue keyframe_effect_record(JSContext *ctx, JSValueConst v);
JSValue keyframe_effect_object(JSContext *ctx, JSValueConst effect);

/* Element.animate() on Element.prototype (§6.8 "The Animatable interface mixin"). */
void keyframe_effect_install_element_members(JSContext *ctx, JSValueConst element_proto);

#endif
