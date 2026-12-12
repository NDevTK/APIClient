/* The web theme's control parts. See native_theme.h. */
#include "check.h"
#include "core/paint/native_theme.h"

void native_theme_part_size(NativeThemePart part, CssPx *width, CssPx *height)
{
    DCHECK(width != NULL && height != NULL, "a theme part's size was asked with nowhere to put it");
    switch (part) {
    case NATIVE_THEME_PART_CHECKBOX:
    case NATIVE_THEME_PART_RADIO:
        /* kCheckboxSize. */
        *width = css_px(13.0);
        *height = css_px(13.0);
        return;
    case NATIVE_THEME_PART_SCROLLBAR_VERTICAL_TRACK:
        /* GetVerticalScrollbarButtonSize's 15x14 with its height taken to 0; NativeThemeAura keeps the width
           where overlay scrollbars are off, as on desktop Linux. */
        *width = css_px(15.0);
        *height = css_px(0.0);
        return;
    case NATIVE_THEME_PART_SCROLLBAR_UP_ARROW:
        /* GetVerticalScrollbarButtonSize's 15x14. */
        *width = css_px(15.0);
        *height = css_px(14.0);
        return;
    }
    DFAILF("theme part %d is not a NativeThemePart", (int)part);
    *width = css_px(0.0);
    *height = css_px(0.0);
}
