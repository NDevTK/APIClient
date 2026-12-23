/* CSS Animations Level 2 §3 "Keyframes": the keyframes a `@keyframes` rule gives an animation of one element. */
#ifndef ENGINE_HOST_BROWSER_CORE_ANIMATION_CSS_KEYFRAME_EFFECT_H
#define ENGINE_HOST_BROWSER_CORE_ANIMATION_CSS_KEYFRAME_EFFECT_H

#include <lexbor/dom/dom.h>

#include "core/css/css_rule.h"

/* `rule`'s keyframes for `el`, whose animation's own easing is `easing`, as core/animation/keyframe_list.h's text: the blocks'
   declarations on `el`'s physical longhands, the last of one offset winning, without the properties an animation cannot
   change. `animation-timing-function` and `animation-composition` in a block are its keyframe's easing and composite
   operation. OWNED. */
char *css_keyframe_effect_frames(lxb_dom_element_t *el, const CssRuleKeyframes *rule, const char *easing);

#endif
