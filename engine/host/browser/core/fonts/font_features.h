/* The OpenType features an element's text is shaped with, as Blink's FontFeatureRange::FromFontDescription lists them
 * (Chromium 159.0.8154.112 third_party/blink/renderer/platform/fonts/shaping/font_features.cc): css-fonts-4 §6.3
 * "Kerning: the font-kerning property" and §6.4 to §6.10's `font-variant` longhands, over HarfBuzz's defaults.
 *
 * Named residual. Not covered: css-fonts-4 §6.12's `font-feature-settings`, which follows these, and css-text-4 §7.4's
 * `text-spacing-trim`, for which Blink adds `chws`. Next diff builds: `font-feature-settings` as a computed value, its
 * tags appended here. Absence shows as: text under `font-feature-settings: "tnum"` as wide as without it.
 *
 * Named residual. Not covered: §9.3's `font-variant-emoji`, which chooses a character's face and not a feature. Next
 * diff builds: Blink's emoji fallback priority in core/fonts/font_matching.c, over an installed emoji face. Absence
 * shows as: U+2708 under `font-variant-emoji: emoji` drawn from a text face. */
#ifndef ENGINE_HOST_BROWSER_CORE_FONTS_FONT_FEATURES_H
#define ENGINE_HOST_BROWSER_CORE_FONTS_FONT_FEATURES_H

#include <harfbuzz/hb.h>
#include <lexbor/dom/dom.h>

#include "core/css/css_keyword.h"

/* One of each property's exclusive features: kerning, four ligature kinds in three features and two, six for numbers,
   four for East Asian forms, one position and two for capitals. */
#define FONT_FEATURES_MAX 20

/* Writes the features of `style`'s text over its whole run, and answers how many. `caps` is the `font-variant-caps`
   keyword the run takes from its font, which core/fonts/small_caps.h decides: `normal` asks for none. */
unsigned font_features_of(lxb_dom_element_t *style, CssKeyword caps, hb_feature_t out[FONT_FEATURES_MAX]);

#endif
