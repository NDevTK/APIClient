/* CSS Animations Level 2 §3 "Keyframes": the keyframes a `@keyframes` rule gives an animation of one element. */
#ifndef ENGINE_HOST_BROWSER_CORE_ANIMATION_CSS_KEYFRAME_EFFECT_H
#define ENGINE_HOST_BROWSER_CORE_ANIMATION_CSS_KEYFRAME_EFFECT_H

#include <lexbor/dom/dom.h>

#include "quickjs.h"
#include "core/animation/keyframe_list.h"
#include "core/css/css_rule.h"

/* `rule`'s keyframes for `el`, whose animation's own easing is `easing`, as core/animation/keyframe_list.h's text: the blocks'
   declarations on `el`'s physical longhands, the last of one offset winning, without the properties an animation cannot
   change. `animation-timing-function` and `animation-composition` in a block are its keyframe's easing and composite
   operation. OWNED. */
char *css_keyframe_effect_frames(lxb_dom_element_t *el, const CssRuleKeyframes *rule, const char *easing);

/* Whether a keyframe can declare `name`, a property or a shorthand: a custom property, or one of CSSOM §2 "Terminology"'s supported
   set that an animation can change. */
bool css_keyframe_property_applies(const char *name);
/* `text` as an <easing-function>, computed with no element, or NULL where it is none. OWNED. */
char *keyframe_easing_of(JSContext *ctx, const char *text);
/* The keyframes `given`, whose declarations may be of shorthands, into `out` with one declaration a longhand: Web Animations §5.3.3
   "Calculating computed keyframes" gives a longhand's own declaration precedence over a shorthand's, and a shorthand of fewer
   longhands' over one of more. The caller releases both. */
void css_keyframes_expand(const KeyframeList *given, KeyframeList *out);

#endif
