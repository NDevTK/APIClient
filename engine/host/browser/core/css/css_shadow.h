/* css-backgrounds-3 §6.1 "Drop Shadows: the box-shadow property"'s `none | <shadow>#`, with
 * `<shadow> = <color>? && [ <length>{2} [ <length [0,∞]> <length>? ]? ] && inset?`, and css-text-decor-4 §4
 * "Text Shadows: the text-shadow property", which names the same production. The grammar a declaration is
 * admitted by, its computed value and its resolved value are one parse.
 *
 * Chrome 155 admits neither a spread nor `inset` in `text-shadow` (measured in Chrome for Testing
 * 155.0.8059.84; the readings are in the commit that added this file), so a text shadow is
 * `<color>? && <length>{2} <length [0,∞]>?`, and its computed value holds three lengths. */

#ifndef ENGINE_HOST_BROWSER_CORE_CSS_CSS_SHADOW_H
#define ENGINE_HOST_BROWSER_CORE_CSS_CSS_SHADOW_H

#include <stdbool.h>

#include "quickjs.h"
#include "core/css/css_color.h"
#include "core/css/css_color_scheme.h"
#include "core/css/css_length.h"

typedef enum {
    CSS_SHADOW_BOX = 1,   /* `box-shadow`: up to four lengths and `inset` */
    CSS_SHADOW_TEXT       /* `text-shadow`: up to three lengths */
} CssShadowKind;

/* `value` (no CSS-wide keyword and no substitution function: the caller answers those first) against the
   grammar: `none`, or each shadow as its colour's specified serialization, its lengths as written (a unitless
   zero as `0px`, a math function simplified) and `inset`, in that order, joined by ", "; NULL for a value
   outside it (page input, so the declaration is dropped). OWNED. */
char *css_shadow_specified(const char *value, CssShadowKind kind);

/* The computed value of a specified value `css_shadow_specified` produced: each shadow's colour computed
   (`currentcolor` stays the keyword, an omitted one is `currentcolor`, a light-dark() is picked by `scheme`),
   its lengths absolute with the omitted blur and spread as `0px`, a negative blur from a math function
   clamped to zero. OWNED. */
char *css_shadow_computed(JSContext *realm, const CssFontMetrics *font, CssColorScheme scheme,
                          const char *specified, CssShadowKind kind);

/* CSSOM §9's resolved value of a computed value `css_shadow_computed` produced: each `currentcolor` replaced by
   `current`, the element's used `color`. OWNED. */
char *css_shadow_resolved(const char *computed, const CssColor *current);

/* One `<shadow>`'s used values: its lengths in CSS pixels, in the value's order, and its colour in sRGB. */
typedef struct {
    CssColor color;
    double   x, y, blur, spread;
    bool     inset;
} CssShadow;

/* The shadows of a computed value `css_shadow_computed` produced, in its order (the first is on top), `currentcolor`
   being `current`; answers how many, zero for `none`, and `*out` takes them, OWNED (free).
   Named residual. Not covered: the environment facts of a length, which the computed value's text does not keep. Next: a
   computed shadow of typed lengths. Absence shows as: a shadow in `vw` that names no viewport in the display list. */
size_t css_shadow_used(const char *computed, CssShadowKind kind, const CssColor *current, CssShadow **out);

/* Whether a computed value is `none`, the value that paints no shadow. */
bool css_shadow_is_none(const char *computed);

#endif
