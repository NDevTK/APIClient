/* The web theme's control parts: Chromium's ui::NativeThemeBase (native_theme_base.cc at 159.0.8154.112), which
 * Blink's WebThemeEngine answers through on Linux, where NativeThemeAura overrides only the scrollbar parts.
 * The scroll bars are core/paint/scrollbar_theme.h's.
 * Named residual. Not covered: the hovered and pressed colours, a customized accent (`accent-color`), the inner spin
 * button, a vertical slider and the progress bar. Next diff builds: the state from :hover and :active and
 * those parts' painters. Absence shows as: a button under the pointer keeping its resting colour. */
#ifndef ENGINE_HOST_BROWSER_CORE_PAINT_NATIVE_THEME_H
#define ENGINE_HOST_BROWSER_CORE_PAINT_NATIVE_THEME_H

#include <stdbool.h>

#include "core/css/css_length.h"
#include "core/paint/display_list.h"

typedef enum {
    NATIVE_THEME_PART_CHECKBOX = 0,
    NATIVE_THEME_PART_RADIO,
    NATIVE_THEME_PART_SCROLLBAR_UP_ARROW,
} NativeThemePart;

/* NativeThemeBase::GetPartSize: `part`'s default physical size in CSS pixels at an effective zoom of 1. */
void native_theme_part_size(NativeThemePart part, CssPx *width, CssPx *height);

/* What a control's painting reads of it: its effective zoom, its state, its used colour scheme and, for a check, what it
   shows. */
typedef struct {
    double zoom;
    bool disabled, dark;
    bool checked, indeterminate;
} NativeThemeState;

/* NativeThemeBase's PaintCheckbox, PaintRadio, PaintButton and PaintTextField over the border box `rect` (x, y, width,
   height in client coordinates), whose edges are snapped to whole pixels as ThemePainter::SnapRectForPaint has them. A
   text field is a text area, a search field and a drop-down box's box too. All are drawn at the control's effective zoom. */
void native_theme_paint_checkbox(DisplayList *out, const CssPx rect[4], const NativeThemeState *s);
void native_theme_paint_radio(DisplayList *out, const CssPx rect[4], const NativeThemeState *s);
void native_theme_paint_button(DisplayList *out, const CssPx rect[4], const NativeThemeState *s);
void native_theme_paint_text_field(DisplayList *out, const CssPx rect[4], const NativeThemeState *s);
/* PaintSliderTrack and PaintSliderThumb over the control's border box: the horizontal track in its middle, filled from its
   start to the thumb, whose centre is `position` of its way (0 at the start, 1 at the end); `rtl` puts the start at the
   right. */
void native_theme_paint_slider(DisplayList *out, const CssPx rect[4], double position, bool rtl, const NativeThemeState *s);
/* PaintMenuList's arrow in `color`, at the end of a drop-down box with borders of `border_left` and `border_right`; `rtl`
   puts it at the left, and `zoom` is the control's effective zoom. */
void native_theme_paint_menu_list_arrow(DisplayList *out, const CssPx rect[4], double border_left, double border_right,
                                        bool rtl, double zoom, const CssColor *color);

/* Blink's ScrollableAreaPainter::DrawPlatformResizerImage over a box's corner (core/layout/box_resizer.h) whose left and top
   edges are given: two slanted lines, dark with a light one below, towards the corner's bottom right, or its bottom left with
   `on_left`. */
void native_theme_paint_resizer(DisplayList *out, double left, double top, bool on_left);

#endif /* ENGINE_HOST_BROWSER_CORE_PAINT_NATIVE_THEME_H */
