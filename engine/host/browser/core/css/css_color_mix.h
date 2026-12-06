/* CSS Color 5 §3 "Mixing Colors: the color-mix() Function"'s §3.3 "Calculating the Result of color-mix", with
 * css-values-5 §6.1 "Normalizing Mix Percentages", over CSS Color 4 §13 "Color Interpolation". Lexbor's
 * `<color>` grammar parses the function; core/css/css_color.c resolves its two colours and asks for the mix. */
#ifndef ENGINE_HOST_BROWSER_CORE_CSS_CSS_COLOR_MIX_H
#define ENGINE_HOST_BROWSER_CORE_CSS_CSS_COLOR_MIX_H

#include <lexbor/css/css.h>

#include "core/css/css_color.h"

/* The colour `mix` computes to from its two colours, already resolved, in the mixing colour space (§10.1
   "Resolving color-mix() Values"). */
CssColor css_color_mix_compute(const lxb_css_value_color_mix_t *mix, const CssColor colors[2]);

#endif
