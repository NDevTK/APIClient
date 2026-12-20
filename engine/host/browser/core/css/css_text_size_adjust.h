/* css-size-adjust-1 §3 "Size adjustment control: the text-size-adjust property": its grammar, specified value
 * and computed value. Compat §3.4.2 "Prefixed legacy name aliases" makes `-webkit-text-size-adjust` its legacy
 * name alias.
 *
 * Where Chrome 155 and the text differ in what a page observes, this follows Chrome (measured in Chrome for
 * Testing 155.0.8059.84; the readings are in the commit that added this file): `none` computes to `100%`, which
 * the section's own note calls equivalent, and a math function's specified value is its simplified `calc()`
 * while its computed value is the bare percentage. */
#ifndef ENGINE_HOST_BROWSER_CORE_CSS_CSS_TEXT_SIZE_ADJUST_H
#define ENGINE_HOST_BROWSER_CORE_CSS_CSS_TEXT_SIZE_ADJUST_H

#include "core/css/css_length.h"

/* `value` (no CSS-wide keyword and no substitution function: the caller answers those first) against
   `auto | none | <percentage [0,∞]>`: the keyword lowercased, the percentage as written, a math function as
   §10.13 serializes its specified value; NULL for a value outside the grammar (page input, so the declaration
   is dropped). OWNED. */
char *css_text_size_adjust_specified(const char *value);

/* The computed value of a specified value this component admitted: `auto`, or a percentage, with §10.12's
   [0,∞] clamp on a math function's result. `realm` and `font` answer a math function's leaves. OWNED. */
char *css_text_size_adjust_computed(JSContext *realm, const CssFontMetrics *font, const char *spec);

#endif
