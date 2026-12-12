/* A box's effective appearance. See layout_theme.h. */
#include <stdlib.h>
#include <string.h>

#include <lexbor/html/html.h>

#include "check.h"
#include "core/css/css_computed_value.h"
#include "core/html/html_form.h"
#include "core/html/integer_microsyntax.h"
#include "core/layout/layout_theme.h"

/* The computed keywords, each with the appearance it names; `auto` names none. */
static const struct {
    const char *keyword;
    LayoutThemeAppearance appearance;
} LT_KEYWORDS[] = {
    { "none", LAYOUT_THEME_APPEARANCE_NONE },
    { "base-select", LAYOUT_THEME_APPEARANCE_BASE_SELECT },
    { "button", LAYOUT_THEME_APPEARANCE_BUTTON },
    { "checkbox", LAYOUT_THEME_APPEARANCE_CHECKBOX },
    { "listbox", LAYOUT_THEME_APPEARANCE_LISTBOX },
    { "menulist", LAYOUT_THEME_APPEARANCE_MENULIST },
    { "menulist-button", LAYOUT_THEME_APPEARANCE_MENULIST_BUTTON },
    { "meter", LAYOUT_THEME_APPEARANCE_METER },
    { "progress-bar", LAYOUT_THEME_APPEARANCE_PROGRESS_BAR },
    { "radio", LAYOUT_THEME_APPEARANCE_RADIO },
    { "searchfield", LAYOUT_THEME_APPEARANCE_SEARCH_FIELD },
    { "textarea", LAYOUT_THEME_APPEARANCE_TEXT_AREA },
    { "textfield", LAYOUT_THEME_APPEARANCE_TEXT_FIELD },
};

static bool lt_is(lxb_dom_node_t *n, lxb_tag_id_t tag)
{
    return n->ns == LXB_NS_HTML && lxb_html_tree_node_is(n, tag);
}

/* HTMLSelectElement::UpdateUsesMenuList: a drop-down box unless `multiple` without a `size` of 1, or a `size`
   (HTML §2.3.4.2's non-negative integer, 0 on failure) above 1. */
static bool lt_select_uses_menu_list(lxb_dom_element_t *el)
{
    size_t len = 0;
    const lxb_char_t *v = lxb_dom_element_get_attribute(el, (const lxb_char_t *)"size", 4, &len);
    bool has_size = lxb_dom_element_has_attribute(el, (const lxb_char_t *)"size", 4);
    HtmlInteger n = { 0 };
    long long size = 0;

    if (v != NULL && html_parse_non_negative_integer((const char *)v, len, &n) && !n.overflow) size = n.value;
    if (lxb_dom_element_has_attribute(el, (const lxb_char_t *)"multiple", 8)) return has_size && size == 1;
    return size <= 1;
}

/* AutoAppearanceFor: the native appearance of `el`'s widget, an input's by its type's InputTypeView. An element
   of no widget, and a UA shadow part, which this engine does not build, answer NONE. */
static LayoutThemeAppearance lt_auto_appearance(lxb_dom_element_t *el)
{
    lxb_dom_node_t *n = lxb_dom_interface_node(el);

    if (lt_is(n, LXB_TAG_BUTTON)) return LAYOUT_THEME_APPEARANCE_BUTTON;
    if (lt_is(n, LXB_TAG_METER)) return LAYOUT_THEME_APPEARANCE_METER;
    if (lt_is(n, LXB_TAG_PROGRESS)) return LAYOUT_THEME_APPEARANCE_PROGRESS_BAR;
    if (lt_is(n, LXB_TAG_TEXTAREA)) return LAYOUT_THEME_APPEARANCE_TEXT_AREA;
    if (lt_is(n, LXB_TAG_SELECT))
        return lt_select_uses_menu_list(el) ? LAYOUT_THEME_APPEARANCE_MENULIST : LAYOUT_THEME_APPEARANCE_LISTBOX;
    if (!lt_is(n, LXB_TAG_INPUT)) return LAYOUT_THEME_APPEARANCE_NONE;
    switch (html_form_input_state(n)) {
    case INPUT_STATE_TEXT: case INPUT_STATE_TEL: case INPUT_STATE_URL: case INPUT_STATE_EMAIL:
    case INPUT_STATE_PASSWORD: case INPUT_STATE_NUMBER:
    /* MultipleFieldsTemporalInputTypeView's, under InputMultipleFieldsUI (stable off Android and iOS). */
    case INPUT_STATE_DATE: case INPUT_STATE_MONTH: case INPUT_STATE_WEEK: case INPUT_STATE_TIME:
    case INPUT_STATE_DATETIME_LOCAL:
        return LAYOUT_THEME_APPEARANCE_TEXT_FIELD;
    case INPUT_STATE_SEARCH: return LAYOUT_THEME_APPEARANCE_SEARCH_FIELD;
    case INPUT_STATE_RANGE: return LAYOUT_THEME_APPEARANCE_SLIDER_HORIZONTAL;
    case INPUT_STATE_COLOR: return LAYOUT_THEME_APPEARANCE_SQUARE_BUTTON;
    case INPUT_STATE_CHECKBOX: return LAYOUT_THEME_APPEARANCE_CHECKBOX;
    case INPUT_STATE_RADIO: return LAYOUT_THEME_APPEARANCE_RADIO;
    case INPUT_STATE_SUBMIT: case INPUT_STATE_RESET: case INPUT_STATE_BUTTON:
        return LAYOUT_THEME_APPEARANCE_PUSH_BUTTON;
    case INPUT_STATE_HIDDEN: case INPUT_STATE_IMAGE: case INPUT_STATE_FILE:
        return LAYOUT_THEME_APPEARANCE_NONE;
    default:
        DFAIL("an `input` answered no input state of HTML §4.10.5.1's table");
        return LAYOUT_THEME_APPEARANCE_NONE;
    }
}

/* AdjustAppearanceWithElementType: `none` stands; `base-select` stands where the element supports it (a select
   other than a multiple-selection drop-down box, with CustomizableSelectMultiplePopup off in 155); `button` stands
   over a push or square button and `menulist-button` over a drop-down box; every other keyword is an alias of
   `auto` (css-ui-4 §6.1's <compat-auto>, and `textfield` except on a search field). */
static LayoutThemeAppearance lt_with_element_type(lxb_dom_element_t *el, LayoutThemeAppearance specified,
                                                  LayoutThemeAppearance native)
{
    lxb_dom_node_t *n = lxb_dom_interface_node(el);

    switch (specified) {
    case LAYOUT_THEME_APPEARANCE_NONE:
        return specified;
    case LAYOUT_THEME_APPEARANCE_BASE_SELECT:
        return lt_is(n, LXB_TAG_SELECT) &&
                       !(lt_select_uses_menu_list(el) &&
                         lxb_dom_element_has_attribute(el, (const lxb_char_t *)"multiple", 8))
                   ? specified : native;
    case LAYOUT_THEME_APPEARANCE_BUTTON:
        return native == LAYOUT_THEME_APPEARANCE_PUSH_BUTTON || native == LAYOUT_THEME_APPEARANCE_SQUARE_BUTTON
                   ? specified : native;
    case LAYOUT_THEME_APPEARANCE_MENULIST_BUTTON:
        return native == LAYOUT_THEME_APPEARANCE_MENULIST ? specified : native;
    case LAYOUT_THEME_APPEARANCE_TEXT_FIELD:
        return lt_is(n, LXB_TAG_INPUT) && html_form_input_state(n) == INPUT_STATE_SEARCH ? specified : native;
    default:
        return native;
    }
}

LayoutThemeAppearance layout_theme_effective_appearance(lxb_dom_element_t *el)
{
    char *computed;
    LayoutThemeAppearance native, out = LAYOUT_THEME_APPEARANCE_NONE;
    bool is_auto, known;
    size_t i;

    DCHECK(el != NULL, "an effective appearance was asked of no element");
    computed = css_computed_value(el, "appearance");
    native = lt_auto_appearance(el);
    /* `auto` is the native appearance, which the element-type step returns unchanged. */
    is_auto = strcmp(computed, "auto") == 0;
    known = is_auto;
    if (is_auto) out = native;
    for (i = 0; !is_auto && i < sizeof LT_KEYWORDS / sizeof LT_KEYWORDS[0]; i++)
        if (strcmp(computed, LT_KEYWORDS[i].keyword) == 0) {
            out = LT_KEYWORDS[i].appearance == native ? native
                                                      : lt_with_element_type(el, LT_KEYWORDS[i].appearance, native);
            known = true;
        }
    DCHECKF(known, "a computed `appearance` of `%s` is outside lexbor's row", computed);
    free(computed);
    /* AdjustAppearanceWithAuthorStyle: IsControlStyled downgrades a push, square or plain button, a progress
       bar, a meter, a menu list, a search field, a text area or a text field whose background or border an
       author declared, the menu list to `menulist-button` and the rest to `none`; it never applies to a
       checkbox or a radio.
       Named residual. Not covered: that downgrade, which asks whether the winning declaration of a background
       or border longhand (or `box-shadow`, for the fields and menu list) came from the author origin, which
       core/css/css_cascade.h does not answer. Next diff builds that answer and the downgrade. Absence shows as
       a text field or button an author gave a border or background keeping its native appearance, where Chrome
       paints the author's CSS box. */
    return out;
}
