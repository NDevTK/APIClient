/* The animations of no owning element whose effect targets an element, held on the element (Blink's ElementAnimations): those
 * Element.animate() made, those a page built, and a canceled CSS animation played again. core/animation/effect_stack.h combines
 * them after the element's CSS animations. An animation is on the list while Web Animations §4.6.7 calls it relevant. */
#ifndef ENGINE_HOST_BROWSER_CORE_ANIMATION_ELEMENT_ANIMATIONS_H
#define ENGINE_HOST_BROWSER_CORE_ANIMATION_ELEMENT_ANIMATIONS_H

#include <stdbool.h>

#include <lexbor/dom/dom.h>

#include "quickjs.h"

void element_animations_init(JSContext *ctx);
void element_animations_free(JSRuntime *rt);

/* Puts `animation` on its target's list, or takes it off the one it is on, after a change of its effect, its effect's target or
   its time. */
void element_animations_update(JSContext *ctx, JSValueConst animation);
/* `el`'s list in composite order, as an array. OWNED. */
JSValue element_animations_of(JSContext *ctx, lxb_dom_element_t *el);
bool element_animations_any(lxb_dom_element_t *el);
/* Web Animations §5.5.2 "Removing replaced animations"'s last condition for the replaceable `animation`: is every property its
   effect targets one that a replaceable animation of a higher composite order on the same target has? */
bool element_animations_replaced(JSContext *ctx, JSValueConst animation);

#endif
