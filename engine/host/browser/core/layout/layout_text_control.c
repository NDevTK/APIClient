/* A form control's default intrinsic content size. See layout_text_control.h. */
#include <math.h>
#include <stdbool.h>
#include <stdlib.h>
#include <string.h>

#include <lexbor/core/str.h>
#include <lexbor/dom/dom.h>
#include <lexbor/html/html.h>

#include "check.h"
#include "core/css/css_computed_value.h"
#include "core/css/css_font_family.h"
#include "core/css/css_length.h"
#include "core/css/font_metrics.h"
#include "core/dom/document.h"
#include "core/fonts/font_matching.h"
#include "core/fonts/font_data.h"
#include "core/fonts/installed_font.h"
#include "core/fonts/open_type_metrics.h"
#include "core/frame/viewport.h"
#include "core/html/html_form.h"
#include "core/html/integer_microsyntax.h"
#include "core/html/number_microsyntax.h"
#include "core/layout/box_subject.h"
#include "core/layout/input_part_size.h"
#include "core/layout/intrinsic_size.h"
#include "core/layout/layout_text_control.h"
#include "core/layout/layout_theme.h"
#include "core/layout/layout_unit.h"
#include "core/layout/used_value.h"
#include "core/paint/native_theme.h"
#include "core/paint/scrollbar_theme.h"

/* layout_text_control.cc's kFontFamiliesWithInvalidCharWidth: families whose fonts lack a usable
   'OS/2'.xAvgCharWidth on some platform, which Chrome measures by the '0' glyph on every platform. */
static const char *const LTC_INVALID_CHAR_WIDTH_FAMILIES[] = {
    "American Typewriter", "Arial Hebrew", "Chalkboard", "Cochin", "Corsiva Hebrew", "Courier",
    "Euphemia UCAS", "Geneva", "Gill Sans", "Hei", "Helvetica", "Hoefler Text", "InaiMathi", "Kai",
    "Lucida Grande", "Marker Felt", "Monaco", "Mshtakan", "New Peninim MT", "Osaka", "Raanana", "STHeiti",
    "Symbol", "Times", "Apple Braille", "Apple LiGothic", "Apple LiSung", "Apple Symbols", "AppleGothic",
    "AppleMyungjo", "#GungSeo", "#HeadLineA", "#PCMyungjo", "#PilGi",
};

/* The '0' glyph's advance in `el`'s font, in CSS pixels: ComputeTextWidth over "0". */
static double ltc_zero_width(lxb_dom_element_t *el)
{
    FontFallbackList faces;
    FontId zero;

    css_font_fallback_list(el, &faces);
    zero = font_matching_font_for_character(&faces, '0', NULL);
    font_fallback_list_free(&faces);
    return css_font_advance_measure_px(el, zero, '0').px;
}

/* HasValidAvgCharWidth: the primary font's average is usable unless it exceeds 1.7 zeros (a face matching it
   to full-width ideographs), or the first family is empty or one of the listed names. Blink's family set is
   an AtomicString set, so the name match is case-sensitive. */
static bool ltc_has_valid_avg_char_width(lxb_dom_element_t *el)
{
    FontId primary = css_first_available_font(el);
    CssFontFamilyList list = { 0 };
    char *family = css_computed_value(el, "font-family");
    const char *first;
    bool listed = false;
    unsigned i;

    if (open_type_metrics_covers(font_data_metrics(primary), '0') &&
        font_metrics_avg_char_width_em(primary) * css_font_size_px(el).px > ltc_zero_width(el) * 1.7) {
        free(family);
        return false;
    }
    /* A CHECK, not a DCHECK: the parse fills `list`, which the release build reads below. */
    CHECK(css_font_family_list(family, &list) && list.n > 0,
          "a computed `font-family` is not a css-fonts-4 §2.1 list of at least one family");
    first = list.v[0].generic != NULL ? list.v[0].generic : list.v[0].name;
    for (i = 0; i < sizeof LTC_INVALID_CHAR_WIDTH_FAMILIES / sizeof LTC_INVALID_CHAR_WIDTH_FAMILIES[0]; i++)
        listed = listed || strcmp(first, LTC_INVALID_CHAR_WIDTH_FAMILIES[i]) == 0;
    listed = listed || first[0] == '\0';
    css_font_family_list_free(&list);
    free(family);
    return !listed;
}

/* GetAvgCharWidth: the primary font's average, rounded up only where its fraction is at least a half, else
   the '0' glyph's advance. */
static double ltc_avg_char_width(lxb_dom_element_t *el)
{
    double w;

    if (!ltc_has_valid_avg_char_width(el)) return ltc_zero_width(el);
    w = font_metrics_avg_char_width_em(css_first_available_font(el)) * css_font_size_px(el).px;
    return fmax(w, round(w));
}

/* Attribute `name` as §2.3.4.2's non-negative integer when it is 1..0x7fffffff, else `fallback`: an input's
   `size` (HTML §4.10.5.3.2, 20), a textarea's `cols` and `rows` (HTML §4.10.11, 20 and 2). */
static unsigned ltc_positive_attribute(lxb_dom_element_t *el, const char *name, unsigned fallback)
{
    size_t len = 0;
    const lxb_char_t *v = lxb_dom_element_get_attribute(el, (const lxb_char_t *)name, strlen(name), &len);
    HtmlInteger n;

    if (v == NULL || len == 0 || !html_parse_non_negative_integer((const char *)v, len, &n) || n.overflow ||
        n.value == 0 || n.value > 0x7fffffffLL)
        return fallback;
    return (unsigned)n.value;
}

/* Whether attribute `name` parses as a finite floating-point number (§2.3.4.3). */
static bool ltc_attr_is_number(lxb_dom_element_t *el, const char *name)
{
    size_t len = 0;
    const lxb_char_t *v = lxb_dom_element_get_attribute(el, (const lxb_char_t *)name, strlen(name), &len);
    double d;

    return v != NULL && html_parse_floating_point((const char *)v, len, &d, NULL);
}

/* TextFieldIntrinsicInlineSize: factor × average plus, where the primary font's average is usable, the excess
   of its widest glyph box over that average; MaxCharWidth is Skia's fXMax − fXMin rounded at the used size
   (SimpleFontData::PlatformInit, Linux). Only the text-field states reach it. */
static CssPx ltc_text_field_inline_size(lxb_dom_element_t *el, HtmlInputState state)
{
    double avg = ltc_avg_char_width(el), result, max_char = 0.0;
    unsigned factor = 20;
    char nbuf[160];

    /* InputTypeView::GetSizeWithDecoration answers `size` for the five states it applies to (HTML §4.10.5.3.2
       "The size attribute"); NumberInputType's answers the default, or a size from min, max and step. */
    if (state == INPUT_STATE_NUMBER) {
        size_t len = 0;
        const lxb_char_t *step = lxb_dom_element_get_attribute(el, (const lxb_char_t *)"step", 4, &len);
        bool any = step != NULL && len == 3 && lexbor_str_data_ncasecmp(step, (const lxb_char_t *)"any", 3);

        if (!any && ltc_attr_is_number(el, "min") && ltc_attr_is_number(el, "max"))
            DFAILF("%s: a number field with a finite `min` and `max` is sized by NumberInputType's render size "
                   "of the two and `step`, plus its inner spin button. Build both",
                   box_subject(el, nbuf, sizeof nbuf));
    } else {
        factor = ltc_positive_attribute(el, "size", 20);
    }
    result = avg * factor;
    if (ltc_has_valid_avg_char_width(el))
        max_char = round(font_metrics_x_extent_em(css_first_available_font(el)) * css_font_size_px(el).px);
    if (max_char > avg) result += max_char - avg;
    return css_px(ceil(result));
}

/* TextFieldIntrinsicBlockSize: the inner editor's line height. TextControlInnerEditorElement gives it the
   field's computed line height, or `normal` where the font size reaches that height, or where the field's
   `height` holds a percentage (a percentage or a calculation with one) or is a length above it; a keyword
   (`auto`, an intrinsic size) changes nothing. */
static CssPx ltc_text_field_block_size(lxb_dom_element_t *el)
{
    CssPx lh = css_px(floor(css_used_line_height_px(el).px));
    CssLength h = css_computed_length(el, "height");
    bool percent = h.kind == CSS_LENGTH_PERCENTAGE || h.kind == CSS_LENGTH_CALCULATED;

    DCHECKF(percent || h.kind == CSS_LENGTH_ABSOLUTE || h.kind == CSS_LENGTH_KEYWORD,
            "a computed `height` is of length kind %d", (int)h.kind);
    if (css_font_size_px(el).px >= lh.px || percent || (h.kind == CSS_LENGTH_ABSOLUTE && h.px.px > lh.px))
        return font_metrics_normal_line_height_px(
            document_active_realm_of(lxb_dom_interface_node(lxb_dom_interface_node(el)->owner_document)),
            css_first_available_font(el), css_font_size_px(el));
    return css_used_line_height_px(el);
}

/* layout_text_control::ScrollbarThickness: a bar's, whatever `scrollbar-width` is. */
static CssPx ltc_scrollbar_thickness(lxb_dom_element_t *el)
{
    const double ratio = viewport_device_pixel_ratio(
        document_active_realm_of(lxb_dom_interface_node(lxb_dom_interface_node(el)->owner_document)));

    return css_px(scrollbar_theme_thickness(ratio, false) / ratio);
}

/* TextAreaIntrinsicInlineSize: `cols` average characters, rounded up, plus a scrollbar where the block axis's
   overflow (`overflow-y`, horizontal-tb) is `scroll` or `auto`. */
static CssPx ltc_text_area_inline_size(lxb_dom_element_t *el)
{
    CssKeyword y = css_computed_keyword(el, "overflow-y");
    double w = ceil(ltc_avg_char_width(el) * ltc_positive_attribute(el, "cols", 20));

    if (y == CSS_KEYWORD_SCROLL || y == CSS_KEYWORD_AUTO) w += ltc_scrollbar_thickness(el).px;
    return css_px(w);
}

/* TextAreaIntrinsicBlockSize: `rows` lines of the inner editor's computed line height, plus a scrollbar where
   the inline axis's `overflow-x` is `scroll`. The inner editor inherits the textarea's line height. */
static CssPx ltc_text_area_block_size(lxb_dom_element_t *el)
{
    double h = css_used_line_height_px(el).px * ltc_positive_attribute(el, "rows", 2);

    if (css_computed_keyword_is(el, "overflow-x", CSS_KEYWORD_SCROLL)) h += ltc_scrollbar_thickness(el).px;
    return css_px(h);
}

/* ThemePartIntrinsicSize, where `el`'s effective appearance is `checkbox` or `radio` (an author's `appearance:
   none` takes the arm away): the part's size at the effective zoom, made logical. The part is square, so both
   writing modes read it alike. */
static bool ltc_theme_part_size(lxb_dom_element_t *el, CssPx *inline_size, CssPx *block_size)
{
    LayoutThemeAppearance appearance = layout_theme_effective_appearance(el);

    if (appearance != LAYOUT_THEME_APPEARANCE_CHECKBOX && appearance != LAYOUT_THEME_APPEARANCE_RADIO) return false;
    native_theme_part_size(appearance == LAYOUT_THEME_APPEARANCE_CHECKBOX ? NATIVE_THEME_PART_CHECKBOX
                                                                          : NATIVE_THEME_PART_RADIO,
                           inline_size, block_size);
    DCHECK(inline_size->px == block_size->px, "a checkbox or radio theme part is not square");
    *inline_size = *block_size = css_px_scale(*inline_size, css_effective_zoom(el));
    return true;
}

/* The primary font's FontMetrics::Height, its rounded ascent and descent. */
static CssPx ltc_font_height(lxb_dom_element_t *el)
{
    return css_px_add(css_font_ascent_px(el), css_font_descent_px(el));
}

/* The menu list's inner element's line height: MenuListInnerElement::CustomStyleForLayoutObject gives an initial
   (`normal`) line height the primary font's Height, and LayoutTheme::AdjustMenuListStyle resets the select's
   line height to the initial value where its effective appearance is `menulist` or `menulist-button`. */
static CssPx ltc_menu_list_line(lxb_dom_element_t *el, LayoutThemeAppearance appearance)
{
    if (appearance == LAYOUT_THEME_APPEARANCE_MENULIST || appearance == LAYOUT_THEME_APPEARANCE_MENULIST_BUTTON ||
        css_computed_line_height(el).kind == CSS_LINE_HEIGHT_NORMAL)
        return ltc_font_height(el);
    return css_used_line_height_px(el);
}

/* LayoutThemeDefault::PopupInternalPaddingStart and End (inline) and Top and Bottom (block) of a select whose
   effective appearance is not `none`: 4, 1 plus the menu list arrow (MenuListArrowWidthInDIP, the
   kScrollbarUpArrow part's width), and 1 and 1, all at the select's effective zoom; all 0 for `none`. */
static void ltc_menu_list_padding(lxb_dom_element_t *el, LayoutThemeAppearance appearance, CssPx *inline_pad,
                                  CssPx *block_start, CssPx *block_pad)
{
    double zoom = css_effective_zoom(el);
    CssPx arrow, unused;

    native_theme_part_size(NATIVE_THEME_PART_SCROLLBAR_UP_ARROW, &arrow, &unused);
    *inline_pad = appearance != LAYOUT_THEME_APPEARANCE_NONE ? css_px((4.0 + 1.0 + arrow.px) * zoom) : css_px(0.0);
    *block_start = appearance != LAYOUT_THEME_APPEARANCE_NONE ? css_px(zoom) : css_px(0.0);
    *block_pad = css_px(2.0 * block_start->px);
}

/* A select's default size where it is a drop-down box: MenuListIntrinsicInlineSize, the widest option label
   rounded up plus the inline paddings, and MenuListIntrinsicBlockSize, the primary font's Height plus the
   inner element's block padding. Under `appearance: none` Blink's block size is indefinite and the content is
   the inner element, one line of ltc_menu_list_line with no padding, which is answered here. A list box has no
   default inline size, and its block size is core/layout/list_box.h's. */
static bool ltc_menu_list_size(lxb_dom_element_t *el, CssPx *inline_size, CssPx *block_size)
{
    LayoutThemeAppearance appearance = layout_theme_effective_appearance(el);
    CssPx inline_pad, block_start, block_pad;
    char nbuf[160];

    if (appearance == LAYOUT_THEME_APPEARANCE_BASE_SELECT) {
        DFAILF("%s: a select in `appearance: base-select` lays out its button and ::picker(select) boxes, which "
               "Blink sizes as ordinary boxes. Build the customizable select's boxes",
               box_subject(el, nbuf, sizeof nbuf));
        return false;
    }
    if (!layout_theme_select_uses_menu_list(el)) return false;
    ltc_menu_list_padding(el, appearance, &inline_pad, &block_start, &block_pad);
    *inline_size = css_px(ceil(intrinsic_menu_list_label_width(el).px) + inline_pad.px);
    *block_size = appearance != LAYOUT_THEME_APPEARANCE_NONE ? css_px_add(ltc_font_height(el), block_pad)
                                                             : ltc_menu_list_line(el, appearance);
    return true;
}

bool layout_text_control_default_size(lxb_dom_element_t *el, CssPx *inline_size, CssPx *block_size)
{
    lxb_dom_node_t *n = lxb_dom_interface_node(el);
    HtmlInputState state;
    char nbuf[160];

    DCHECK(el != NULL && inline_size != NULL && block_size != NULL,
           "a default intrinsic size was asked with no element or nowhere to put it");
    if (n->ns != LXB_NS_HTML) return false;
    if (lxb_html_tree_node_is(n, LXB_TAG_TEXTAREA)) {
        if (!css_computed_keyword_is(el, "writing-mode", CSS_KEYWORD_HORIZONTAL_TB))
            DFAILF("%s: a textarea in a vertical writing mode takes its scrollbars from the other overflow axes "
                   "(OverflowBlockDirection is `overflow-x`). Build that arm", box_subject(el, nbuf, sizeof nbuf));
        *inline_size = ltc_text_area_inline_size(el);
        *block_size = ltc_text_area_block_size(el);
        return true;
    }
    if (lxb_html_tree_node_is(n, LXB_TAG_SELECT)) return ltc_menu_list_size(el, inline_size, block_size);
    if (!lxb_html_tree_node_is(n, LXB_TAG_INPUT)) return false;
    state = html_form_input_state(n);
    switch (state) {
    case INPUT_STATE_TEXT: case INPUT_STATE_SEARCH: case INPUT_STATE_TEL: case INPUT_STATE_URL:
    case INPUT_STATE_EMAIL: case INPUT_STATE_PASSWORD: case INPUT_STATE_NUMBER:
        *inline_size = ltc_text_field_inline_size(el, state);
        *block_size = ltc_text_field_block_size(el);
        return true;
    case INPUT_STATE_CHECKBOX: case INPUT_STATE_RADIO:
        return ltc_theme_part_size(el, inline_size, block_size);
    case INPUT_STATE_HIDDEN: case INPUT_STATE_IMAGE: case INPUT_STATE_SUBMIT: case INPUT_STATE_RESET:
    case INPUT_STATE_BUTTON:
        return false;
    default:
        DCHECKF(input_part_state(state), "%s: an input is in a state with no default size", box_subject(el, nbuf, sizeof nbuf));
        input_part_default_size(el, state, inline_size, block_size);
        return true;
    }
}

bool layout_text_control_baseline_ask(lxb_dom_element_t *el)
{
    CssPx inline_size, line, content;
    HtmlInputState state;

    if (lxb_html_tree_node_is(lxb_dom_interface_node(el), LXB_TAG_TEXTAREA)) return true;
    if (!layout_text_control_default_size(el, &inline_size, &line)) return true;
    if (!lxb_html_tree_node_is(lxb_dom_interface_node(el), LXB_TAG_SELECT)) {
        state = html_form_input_state(lxb_dom_interface_node(el));
        if (state == INPUT_STATE_CHECKBOX || state == INPUT_STATE_RADIO) return true;
    }
    return used_value_content_ask(el, true, &content);
}

bool layout_text_control_baseline(lxb_dom_element_t *el, CssPx *from_content_top)
{
    CssPx inline_size, line, content, offset, a, d, lead, half;
    HtmlInputState state;

    DCHECK(from_content_top != NULL, "a form control's baseline was asked with nowhere to put it");
    /* A textarea's lines are its content's: its baseline is the inline-block's own (CSS 2.2 §10.8.1). */
    if (lxb_html_tree_node_is(lxb_dom_interface_node(el), LXB_TAG_TEXTAREA)) return false;
    if (!layout_text_control_default_size(el, &inline_size, &line)) return false;
    if (lxb_html_tree_node_is(lxb_dom_interface_node(el), LXB_TAG_SELECT)) {
        /* A drop-down box is a flex container whose one item is its inner element, centred in the content box
           by auto margins (safe: an overflowing item stays at the start), and its baseline is that item's line:
           the inner element's block-start padding, then its line's floored half-leading and ascent. */
        LayoutThemeAppearance appearance = layout_theme_effective_appearance(el);
        CssPx inline_pad, block_start, block_pad, inner;

        ltc_menu_list_padding(el, appearance, &inline_pad, &block_start, &block_pad);
        line = ltc_menu_list_line(el, appearance);
        inner = css_px_add(line, block_pad);
        content = used_value_content_px(el, true);
        offset = layout_unit_truncate(css_px_scale(css_px_max(css_px_sub(content, inner), css_px(0.0)), 0.5));
        a = css_font_ascent_px(el);
        d = css_font_descent_px(el);
        lead = css_px_sub(line, css_px_add(a, d));
        half = css_px_atom("Blink CalculateLeadingSpace: floor(leading / 2)", &lead, 1, floor(lead.px / 2.0));
        *from_content_top = css_px_add(css_px_add(offset, block_start), css_px_add(a, half));
        return true;
    }
    state = html_form_input_state(lxb_dom_interface_node(el));
    if (state == INPUT_STATE_CHECKBOX || state == INPUT_STATE_RADIO) {
        /* LayoutTheme::AdjustCheckboxStyle and AdjustRadioStyle, which run for the effective appearance that
           gave the default size, set the inline-block baseline edge to the border box and ignore `overflow`
           for it.
           Named residual. Not covered: their reset of an author's padding and border to the initial values,
           which getComputedStyle reports. Next diff builds LayoutTheme::AdjustStyle's resets at the computed
           value. Absence shows as a checkbox an author gave a border or padding laid out larger than 13x13. */
        *from_content_top = css_px_sub(used_value_border_edge_px(el, true), used_value_leading_edge_px(el, true));
        return true;
    }
    if (input_part_state(state)) {
        *from_content_top = input_part_baseline(el, state, used_value_content_px(el, true),
                                                css_px_sub(used_value_border_edge_px(el, true),
                                                           used_value_leading_edge_px(el, true)));
        return true;
    }
    /* `-internal-align-content-block: center` centres the inner editor in the content box, as a button's
       content is (core/layout/button_layout.h); the line's half-leading is floored as CalculateLeadingSpace
       floors it (core/layout/line_box.c). */
    content = used_value_content_px(el, true);
    offset = layout_unit_truncate(css_px_scale(css_px_max(css_px_sub(content, line), css_px(0.0)), 0.5));
    a = css_font_ascent_px(el);
    d = css_font_descent_px(el);
    lead = css_px_sub(line, css_px_add(a, d));
    half = css_px_atom("Blink CalculateLeadingSpace: floor(leading / 2)", &lead, 1, floor(lead.px / 2.0));
    *from_content_top = css_px_add(offset, css_px_add(a, half));
    return true;
}
