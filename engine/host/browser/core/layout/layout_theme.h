/* A box's effective appearance: Blink's LayoutTheme::AdjustStyle at Chromium 159.0.8154.112, which resolves the
 * computed `appearance` (css-ui-4 §6.1 "Switching appearance: the appearance property") against the element's
 * own widget (AdjustAppearanceWithElementType over AutoAppearanceFor) and its author styling
 * (AdjustAppearanceWithAuthorStyle). css-ui-4 §6.1 leaves which elements are "widgets" and their native
 * appearance to the host language and the agent; a page observes Chrome's through layout, so it is followed. */
#ifndef ENGINE_HOST_BROWSER_CORE_LAYOUT_LAYOUT_THEME_H
#define ENGINE_HOST_BROWSER_CORE_LAYOUT_LAYOUT_THEME_H

#include <lexbor/dom/dom.h>

/* Blink's AppearanceValue members an effective appearance can hold: the computed keywords other than `auto`,
   and the native appearances AutoAppearanceFor answers that no keyword spells. */
typedef enum {
    LAYOUT_THEME_APPEARANCE_NONE = 0,
    LAYOUT_THEME_APPEARANCE_BASE_SELECT,
    LAYOUT_THEME_APPEARANCE_BUTTON,
    LAYOUT_THEME_APPEARANCE_CHECKBOX,
    LAYOUT_THEME_APPEARANCE_LISTBOX,
    LAYOUT_THEME_APPEARANCE_MENULIST,
    LAYOUT_THEME_APPEARANCE_MENULIST_BUTTON,
    LAYOUT_THEME_APPEARANCE_METER,
    LAYOUT_THEME_APPEARANCE_PROGRESS_BAR,
    LAYOUT_THEME_APPEARANCE_PUSH_BUTTON,
    LAYOUT_THEME_APPEARANCE_RADIO,
    LAYOUT_THEME_APPEARANCE_SEARCH_FIELD,
    LAYOUT_THEME_APPEARANCE_SLIDER_HORIZONTAL,
    LAYOUT_THEME_APPEARANCE_SQUARE_BUTTON,
    LAYOUT_THEME_APPEARANCE_TEXT_AREA,
    LAYOUT_THEME_APPEARANCE_TEXT_FIELD,
} LayoutThemeAppearance;

/* HTMLSelectElement::UpdateUsesMenuList: whether `select` is a drop-down box, which it is unless `multiple`
   without a `size` of 1, or a `size` (HTML §2.3.4.2's non-negative integer, 0 on failure) above 1. */
bool layout_theme_select_uses_menu_list(lxb_dom_element_t *select);

/* `el`'s effective appearance, from its computed `appearance`. `el`'s style has been asked. */
LayoutThemeAppearance layout_theme_effective_appearance(lxb_dom_element_t *el);

/* Whether `el`'s computed `line-height` is `normal` whatever it cascaded to: an input button or a drop-down box that is
   painted natively (LayoutTheme::AdjustPushButtonStyle and AdjustMenuListStyle). It asks no length of `el`, so a length in
   `lh` may ask it. */
bool layout_theme_resets_line_height(lxb_dom_element_t *el);

#endif /* ENGINE_HOST_BROWSER_CORE_LAYOUT_LAYOUT_THEME_H */
