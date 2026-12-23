/* Web Animations Level 1 §5.4 "Combining effects": an element's effect stack, whose result css-cascade-5 §6.2 "Cascading
 * Origins" adds to its cascade as the animation origin's declarations and the transition origin's.
 *
 * Every animated value is read here, a transition's as a CSS animation's. The keyframes' values are computed on `el` as it is
 * without its effects (core/dom/pseudo_element.h's restyled subject), under the values of the properties theirs may read: the
 * custom properties are combined first, then those a length or a colour reads (font-size, color ...), then the rest, as
 * Blink's StyleCascade applies its interpolations. A stack is `el`'s CSS animations in composite order over its base style, then
 * the animations of no owning element that target it (core/animation/element_animations.h), and its running transitions, which
 * CSS Transitions Level 1 §4 leaves out where an animation has their property. */
#ifndef ENGINE_HOST_BROWSER_CORE_ANIMATION_EFFECT_STACK_H
#define ENGINE_HOST_BROWSER_CORE_ANIMATION_EFFECT_STACK_H

#include <stdbool.h>
#include <stdint.h>

#include <lexbor/dom/dom.h>

#include "quickjs.h"
#include "core/css/css_cascaded_style.h"
#include "core/css/css_property_consumer.h"

/* Adds the declarations of `el`'s effect stack to its open collection `s` at Order of Appearance position `seq`. Asked inside a
   cascade record that applies animations (css_cascade_pass_animations_apply), after `el`'s own rules were matched. */
void effect_stack_collect(lxb_dom_element_t *el, CssCascadedStyle *s, uint32_t seq);

/* The value of `prop` that `animation`'s effect alone gives `el` as the held cascade record styles it, and the effect's progress
   in `*progress`; NULL where the effect is not in effect or does not animate `prop`. OWNED. */
char *effect_stack_animation_value(JSContext *ctx, lxb_dom_element_t *el, JSValueConst animation, const char *prop,
                                   double *progress);

/* What `animation`'s effect makes of its keyframes at its time, as a text that is equal at two times only where its effect
   value is: for each property it animates, the two keyframes around its progress and how far between them it is, which is
   left out between two keyframes that declare the same. OWNED. */
char *effect_stack_sample(JSContext *ctx, JSValueConst animation);

/* The most a property the effect `fx` of an animation has keyframes for reaches (core/css/css_property_consumer.h), in effect or
   not, and the element it reaches in `*el`, a pseudo-element's originating one: NULL where it has no target or no keyframes. */
CssPropertyReach effect_stack_reach(JSContext *ctx, JSValueConst fx, lxb_dom_element_t **el);

/* Web Animations §6.4's commitStyles() partial effect stack: `el`'s effects of a composite order up to `animation`'s, and its own
   whatever its replace state, over the base style. `put` is given each property `animation` targets with its value there. Asked
   inside a cascade record that applies animations. */
void effect_stack_commit(JSContext *ctx, lxb_dom_element_t *el, JSValueConst animation,
                         void (*put)(void *opaque, const char *name, const char *value), void *opaque);

/* Whether an animation of `el`, a transition apart, is in effect on `prop`. */
bool effect_stack_animates(JSContext *ctx, lxb_dom_element_t *el, const char *prop);

#endif
