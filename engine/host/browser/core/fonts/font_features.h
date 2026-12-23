/* The OpenType features an element's text is shaped with, as Blink's FontFeatureRange::FromFontDescription lists them
 * (Chromium 159.0.8154.112 third_party/blink/renderer/platform/fonts/shaping/font_features.cc): css-fonts-4 §6.3
 * "Kerning: the font-kerning property" and §6.4 to §6.10's `font-variant` longhands, over HarfBuzz's defaults.
 *
 * §6.12's `font-feature-settings` follows these, so its value for a feature is the one HarfBuzz applies.
 *
 * Named residual. Not covered: css-text-4 §7.4's `text-spacing-trim`, for which Blink adds `chws`. Next diff builds: that
 * property. Absence shows as: two adjacent CJK brackets as wide apart as two characters.
 *
 * Named residual. Not covered: §9.3's `font-variant-emoji`, which chooses a character's face and not a feature. Next
 * diff builds: Blink's emoji fallback priority in core/fonts/font_matching.c, over an installed emoji face. Absence
 * shows as: U+2708 under `font-variant-emoji: emoji` drawn from a text face. */
#ifndef ENGINE_HOST_BROWSER_CORE_FONTS_FONT_FEATURES_H
#define ENGINE_HOST_BROWSER_CORE_FONTS_FONT_FEATURES_H

#include <harfbuzz/hb.h>
#include <lexbor/dom/dom.h>

#include "core/css/css_keyword.h"

/* The features of `style`'s text over its whole run, `*n` of them, which the caller frees with lexbor_free; NULL for none.
   `caps` is the `font-variant-caps` keyword the run takes from its font, which core/fonts/small_caps.h decides: `normal`
   asks for none. */
hb_feature_t *font_features_of(lxb_dom_element_t *style, CssKeyword caps, unsigned *n);

#endif
