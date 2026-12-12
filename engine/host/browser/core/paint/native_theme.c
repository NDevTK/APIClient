/* The web theme's control parts. See native_theme.h. */
#include "check.h"
#include "core/paint/native_theme.h"

void native_theme_part_size(NativeThemePart part, CssPx *width, CssPx *height)
{
    DCHECK(width != NULL && height != NULL, "a theme part's size was asked with nowhere to put it");
    DCHECKF(part == NATIVE_THEME_PART_CHECKBOX || part == NATIVE_THEME_PART_RADIO,
            "theme part %d is not a NativeThemePart", (int)part);
    /* kCheckboxSize, which GetPartSize answers for both parts. */
    *width = css_px(13.0);
    *height = css_px(13.0);
}
