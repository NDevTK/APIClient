/* css-fonts-4 §6 "Font Feature Properties": the computed values of `font-variant`'s list-valued longhands. The
 * keyword longhands (`font-variant-caps`, `-position`, `-emoji`) are core/css/css_property_id.h KEYWORD rows. */
#ifndef ENGINE_HOST_BROWSER_CORE_CSS_CSS_FONT_VARIANT_H
#define ENGINE_HOST_BROWSER_CORE_CSS_CSS_FONT_VARIANT_H

#include "core/css/css_property_id.h"

/* The computed text of `id` (FONT_VARIANT_LIGATURES, _NUMERIC, _EAST_ASIAN or _ALTERNATES) whose specified value
 * serializes as `spec`. Each line's `Computed value: specified keyword(s)` leaves the order open; Chrome 159 keeps
 * the author's order in the specified value and writes the computed one in the order of the property's terms, with
 * the four `no-*` ligature terms together as `none`. Takes `spec`; the answer is owned by the caller. */
char *css_font_variant_computed(CssPropertyId id, char *spec);

#endif /* ENGINE_HOST_BROWSER_CORE_CSS_CSS_FONT_VARIANT_H */
