/* The web theme's control parts: Chromium's ui::NativeThemeBase (native_theme_base.cc at 159.0.8154.112), which
 * Blink's WebThemeEngine answers through on Linux, where NativeThemeAura overrides only the scrollbar parts.
 * Named residual. Not covered: painting a part (NativeThemeBase::PaintCheckbox, PaintRadio, the scrollbar parts).
 * Next diff builds the theme painter over these parts. Absence shows as a checkbox or radio laid out at its size
 * and painting nothing. */
#ifndef ENGINE_HOST_BROWSER_CORE_PAINT_NATIVE_THEME_H
#define ENGINE_HOST_BROWSER_CORE_PAINT_NATIVE_THEME_H

#include "core/css/css_length.h"

typedef enum {
    NATIVE_THEME_PART_CHECKBOX = 0,
    NATIVE_THEME_PART_RADIO,
    NATIVE_THEME_PART_SCROLLBAR_VERTICAL_TRACK,
    NATIVE_THEME_PART_SCROLLBAR_UP_ARROW,
} NativeThemePart;

/* NativeThemeBase::GetPartSize: `part`'s default physical size in CSS pixels at an effective zoom of 1. */
void native_theme_part_size(NativeThemePart part, CssPx *width, CssPx *height);

#endif /* ENGINE_HOST_BROWSER_CORE_PAINT_NATIVE_THEME_H */
