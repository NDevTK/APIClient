/*
 * Copyright (C) 2021-2023 Alexander Borisov
 *
 * Author: Alexander Borisov <borisov@lexbor.com>
 */

#ifndef LXB_CSS_PROPERTY_H
#define LXB_CSS_PROPERTY_H

#ifdef __cplusplus
extern "C" {
#endif

#include "lexbor/core/serialize.h"
#include "lexbor/core/array_obj.h"
#include "lexbor/css/base.h"
#include "lexbor/css/value.h"
#include "lexbor/css/unit/const.h"
#include "lexbor/css/property/const.h"


/* A keyword row's value: one keyword of the row's entry `keywords`, or a CSS-wide keyword. */
typedef struct {
    lxb_css_value_type_t type;
}
lxb_css_property__keyword_t;

typedef struct {
    lxb_css_property_type_t type;
    lexbor_str_t            value;
}
lxb_css_property__undef_t;

typedef struct {
    lexbor_str_t name;
    lexbor_str_t value;
}
lxb_css_property__custom_t;

typedef struct {
    lxb_css_display_type_t a;
    lxb_css_display_type_t b;
    lxb_css_display_type_t c;
}
lxb_css_property_display_t;

typedef lxb_css_value_integer_type_t lxb_css_property_order_t;

/* Chrome's first flexible box and its `-webkit-line-clamp`, whose type is LXB_CSS_VALUE_NONE for `none`. */
typedef lxb_css_value_number_type_t lxb_css_property__webkit_box_flex_t;
typedef lxb_css_value_integer_type_t lxb_css_property__webkit_box_ordinal_group_t;
typedef lxb_css_value_integer_type_t lxb_css_property__webkit_line_clamp_t;

/* css-multicol-2 §4 "The number and size of columns". `columns` holds the CSS-wide keyword of a whole value in
   `width`, and no `column-wrap`, which it resets. */
typedef lxb_css_value_length_type_t lxb_css_property_column_width_t;
typedef lxb_css_value_integer_type_t lxb_css_property_column_count_t;
typedef lxb_css_value_length_type_t lxb_css_property_column_height_t;
typedef struct {
    lxb_css_property_column_width_t  width;
    lxb_css_property_column_count_t  count;
    lxb_css_property_column_height_t height;
}
lxb_css_property_columns_t;

typedef struct {
    lxb_css_visibility_type_t type;
}
lxb_css_property_visibility_t;

typedef lxb_css_value_length_percentage_t lxb_css_property_width_t;
typedef lxb_css_value_length_percentage_t lxb_css_property_height_t;
typedef lxb_css_value_length_percentage_t lxb_css_property_min_width_t;
typedef lxb_css_value_length_percentage_t lxb_css_property_min_height_t;
typedef lxb_css_value_length_percentage_t lxb_css_property_max_width_t;
typedef lxb_css_value_length_percentage_t lxb_css_property_max_height_t;
typedef lxb_css_value_length_percentage_t lxb_css_property_inline_size_t;
typedef lxb_css_value_length_percentage_t lxb_css_property_block_size_t;
typedef lxb_css_value_length_percentage_t lxb_css_property_min_inline_size_t;
typedef lxb_css_value_length_percentage_t lxb_css_property_min_block_size_t;
typedef lxb_css_value_length_percentage_t lxb_css_property_max_inline_size_t;
typedef lxb_css_value_length_percentage_t lxb_css_property_max_block_size_t;
typedef lxb_css_value_length_percentage_t lxb_css_property_margin_top_t;
typedef lxb_css_value_length_percentage_t lxb_css_property_margin_right_t;
typedef lxb_css_value_length_percentage_t lxb_css_property_margin_bottom_t;
typedef lxb_css_value_length_percentage_t lxb_css_property_margin_left_t;
typedef lxb_css_value_length_percentage_t lxb_css_property_padding_top_t;
typedef lxb_css_value_length_percentage_t lxb_css_property_padding_right_t;
typedef lxb_css_value_length_percentage_t lxb_css_property_padding_bottom_t;
typedef lxb_css_value_length_percentage_t lxb_css_property_padding_left_t;
typedef lxb_css_value_length_percentage_t lxb_css_property_margin_block_start_t;
typedef lxb_css_value_length_percentage_t lxb_css_property_margin_block_end_t;
typedef lxb_css_value_length_percentage_t lxb_css_property_margin_inline_start_t;
typedef lxb_css_value_length_percentage_t lxb_css_property_margin_inline_end_t;
typedef lxb_css_value_length_percentage_t lxb_css_property_padding_block_start_t;
typedef lxb_css_value_length_percentage_t lxb_css_property_padding_block_end_t;
typedef lxb_css_value_length_percentage_t lxb_css_property_padding_inline_start_t;
typedef lxb_css_value_length_percentage_t lxb_css_property_padding_inline_end_t;
typedef lxb_css_value_length_percentage_t lxb_css_property_row_gap_t;
typedef lxb_css_value_length_percentage_t lxb_css_property_column_gap_t;

typedef struct {
    lxb_css_box_sizing_type_t type;
}
lxb_css_property_box_sizing_t;

typedef struct {
    lxb_css_property_margin_top_t    top;
    lxb_css_property_margin_right_t  right;
    lxb_css_property_margin_bottom_t bottom;
    lxb_css_property_margin_left_t   left;
}
lxb_css_property_margin_t;

typedef struct {
    lxb_css_property_padding_top_t    top;
    lxb_css_property_padding_right_t  right;
    lxb_css_property_padding_bottom_t bottom;
    lxb_css_property_padding_left_t   left;
}
lxb_css_property_padding_t;

/* The one-keyword-per-group lists of css-fonts-4 §6.4, §6.7 and §6.10: `type` is `normal`, `none`, a CSS-wide keyword,
   or LXB_CSS_VALUE__LIST with the keywords in the order they are written, ended by LXB_CSS_VALUE__UNDEF. */
enum { LXB_CSS_FONT_VARIANT_TERMS = 5 };

typedef struct {
    lxb_css_value_type_t type;
    lxb_css_value_type_t terms[LXB_CSS_FONT_VARIANT_TERMS + 1];
}
lxb_css_property__terms_t;

typedef lxb_css_property__terms_t lxb_css_property_font_variant_ligatures_t;
typedef lxb_css_property__terms_t lxb_css_property_font_variant_numeric_t;
typedef lxb_css_property__terms_t lxb_css_property_font_variant_east_asian_t;

/* css-fonts-4 §6.8 "Alternates and swashes: the font-variant-alternates property": `normal`, a CSS-wide keyword, or
   LXB_CSS_VALUE__LIST with the feature value names of each function the value holds (`length` 0 for one it does
   not), in the order `lxb_css_font_variant_alternates_functions` names them. The strings are the memory's. */
enum { LXB_CSS_FONT_VARIANT_ALTERNATES = 6 };

typedef struct {
    lexbor_str_t *names;
    size_t        length;
}
lxb_css_property_font_variant_alternate_t;

typedef struct {
    lxb_css_value_type_t                      type;
    bool                                      historical_forms;
    lxb_css_property_font_variant_alternate_t functions[LXB_CSS_FONT_VARIANT_ALTERNATES];
}
lxb_css_property_font_variant_alternates_t;

/* stylistic, styleset, character-variant, swash, ornaments, annotation. */
LXB_EXTERN const lxb_css_value_type_t lxb_css_font_variant_alternates_functions[LXB_CSS_FONT_VARIANT_ALTERNATES];

/* css-fonts-4 §6.11's `font-variant`: each longhand's value, or one CSS-wide keyword in all seven. */
typedef struct {
    lxb_css_property_font_variant_ligatures_t  ligatures;
    lxb_css_value_type_t                       caps;
    lxb_css_property_font_variant_alternates_t alternates;
    lxb_css_property_font_variant_numeric_t    numeric;
    lxb_css_property_font_variant_east_asian_t east_asian;
    lxb_css_value_type_t                       position;
    lxb_css_value_type_t                       emoji;
}
lxb_css_property_font_variant_t;

/* css-fonts-4 §2.8.5's `font-synthesis`: each longhand's keyword, `auto` or `none`, or one CSS-wide keyword in
   all three. */
typedef struct {
    lxb_css_value_type_t weight;
    lxb_css_value_type_t style;
    lxb_css_value_type_t small_caps;
}
lxb_css_property_font_synthesis_t;

/* CSS Gaps 1 §2.2's `gap`: `column` is __UNDEF when the value omits it. */
typedef struct {
    lxb_css_property_row_gap_t    row;
    lxb_css_property_column_gap_t column;
}
lxb_css_property_gap_t;

typedef struct {
    lxb_css_value_type_t        style;
    lxb_css_value_length_type_t width;
    lxb_css_value_color_t       color;
}
lxb_css_property_border_t;

typedef lxb_css_property_border_t lxb_css_property_border_top_t;
typedef lxb_css_property_border_t lxb_css_property_border_right_t;
typedef lxb_css_property_border_t lxb_css_property_border_bottom_t;
typedef lxb_css_property_border_t lxb_css_property_border_left_t;

typedef lxb_css_value_color_t lxb_css_property_border_top_color_t;
typedef lxb_css_value_color_t lxb_css_property_border_right_color_t;
typedef lxb_css_value_color_t lxb_css_property_border_bottom_color_t;
typedef lxb_css_value_color_t lxb_css_property_border_left_color_t;

/* css-ui-4 §3's outline longhands. outline-color's `type` may also be LXB_CSS_VALUE__WEBKIT_FOCUS_RING_COLOR;
   outline-width's is thin, medium, thick, a length or a math function; outline-offset's a length or a math
   function. */
typedef lxb_css_value_color_t lxb_css_property_outline_color_t;
typedef lxb_css_value_length_type_t lxb_css_property_outline_width_t;
typedef lxb_css_value_length_type_t lxb_css_property_outline_offset_t;

/* css-backgrounds-3 §4.1 "Curve Radii: the border-radius properties": a corner's horizontal and vertical
   radius. A CSS-wide keyword is held in `h.type` and `v` copies it. */
typedef struct {
    lxb_css_value_length_percentage_t h;
    lxb_css_value_length_percentage_t v;
}
lxb_css_property_border_radius_corner_t;

typedef lxb_css_property_border_radius_corner_t lxb_css_property_border_top_left_radius_t;
typedef lxb_css_property_border_radius_corner_t lxb_css_property_border_top_right_radius_t;
typedef lxb_css_property_border_radius_corner_t lxb_css_property_border_bottom_right_radius_t;
typedef lxb_css_property_border_radius_corner_t lxb_css_property_border_bottom_left_radius_t;

/* The `border-radius` shorthand: the four corners' horizontal and vertical radii, in top-left, top-right,
   bottom-right, bottom-left order. A CSS-wide keyword is held in every member's `type`. */
typedef struct {
    lxb_css_value_length_percentage_t h[4];
    lxb_css_value_length_percentage_t v[4];
}
lxb_css_property_border_radius_t;

typedef lxb_css_value_color_t lxb_css_property_background_color_t;

typedef lxb_css_value_color_t lxb_css_property_color_t;
typedef lxb_css_value_number_percentage_t lxb_css_property_opacity_t;

typedef struct {
    lxb_css_position_type_t type;
}
lxb_css_property_position_t;

typedef lxb_css_value_length_percentage_t lxb_css_property_top_t;
typedef lxb_css_value_length_percentage_t lxb_css_property_right_t;
typedef lxb_css_value_length_percentage_t lxb_css_property_bottom_t;
typedef lxb_css_value_length_percentage_t lxb_css_property_left_t;

typedef lxb_css_value_length_percentage_t lxb_css_property_inset_block_start_t;
typedef lxb_css_value_length_percentage_t lxb_css_property_inset_inline_start_t;
typedef lxb_css_value_length_percentage_t lxb_css_property_inset_block_end_t;
typedef lxb_css_value_length_percentage_t lxb_css_property_inset_inline_end_t;

typedef struct {
    lxb_css_text_justify_type_t type;
}
lxb_css_property_text_justify_t;

typedef struct {
    lxb_css_value_length_percentage_t length;
    lxb_css_text_indent_type_t        type;
    lxb_css_text_indent_type_t        hanging;
    lxb_css_text_indent_type_t        each_line;
}
lxb_css_property_text_indent_t;

typedef struct {
    lxb_css_value_type_t collapse;
    lxb_css_value_type_t wrap;
}
lxb_css_property_white_space_t;

typedef struct {
    lxb_css_value_type_t mode;
    lxb_css_value_type_t style;
}
lxb_css_property_text_wrap_t;

typedef lxb_css_value_number_length_t lxb_css_property_tab_size_t;

typedef struct {
    lxb_css_word_break_type_t type;
}
lxb_css_property_word_break_t;

typedef struct {
    lxb_css_line_break_type_t type;
}
lxb_css_property_line_break_t;

typedef struct {
    lxb_css_hyphens_type_t type;
}
lxb_css_property_hyphens_t;

typedef struct {
    lxb_css_overflow_wrap_type_t type;
}
lxb_css_property_overflow_wrap_t;

typedef lxb_css_value_length_percentage_t lxb_css_property_word_spacing_t;
typedef lxb_css_value_length_percentage_t lxb_css_property_letter_spacing_t;

typedef struct {
    lxb_css_hanging_punctuation_type_t type_first;
    lxb_css_hanging_punctuation_type_t force_allow;
    lxb_css_hanging_punctuation_type_t last;
}
lxb_css_property_hanging_punctuation_t;

typedef struct lxb_css_property_family_name lxb_css_property_family_name_t;

struct lxb_css_property_family_name {
    bool generic;

    union {
        lxb_css_font_family_type_t type;
        lexbor_str_t               str;
    } u;

    lxb_css_property_family_name_t *next;
    lxb_css_property_family_name_t *prev;
};

typedef struct {
    lxb_css_property_family_name_t *first;
    lxb_css_property_family_name_t *last;

    size_t                         count;
}
lxb_css_property_font_family_t;

typedef lxb_css_value_number_type_t lxb_css_property_font_weight_t;
typedef lxb_css_value_percentage_type_t lxb_css_property_font_stretch_t;
typedef lxb_css_value_angle_type_t lxb_css_property_font_style_t;
typedef lxb_css_value_length_percentage_type_t lxb_css_property_font_size_t;

typedef struct {
    lxb_css_flex_direction_type_t type;
}
lxb_css_property_flex_direction_t;

typedef struct {
    lxb_css_flex_wrap_type_t type;
}
lxb_css_property_flex_wrap_t;

typedef struct {
    lxb_css_flex_direction_type_t type_direction;
    lxb_css_flex_wrap_type_t      wrap;
}
lxb_css_property_flex_flow_t;

typedef lxb_css_value_number_type_t lxb_css_property_flex_grow_t;
typedef lxb_css_value_number_type_t lxb_css_property_flex_shrink_t;
typedef lxb_css_property_width_t lxb_css_property_flex_basis_t;

typedef struct {
    lxb_css_flex_type_t            type;
    lxb_css_property_flex_grow_t   grow;
    lxb_css_property_flex_shrink_t shrink;
    lxb_css_property_flex_basis_t  basis;
}
lxb_css_property_flex_t;

/* css-align-3's six alignment longhands share one value: the alignment keyword, the §4.4 <overflow-position>
   before a positional keyword, the §4.2 baseline preference (first for a bare `baseline`) and justify-items'
   `legacy` beside left, right or center. An absent part is LXB_CSS_VALUE__UNDEF, or false. */
typedef struct {
    lxb_css_value_type_t type;
    lxb_css_value_type_t overflow;
    lxb_css_value_type_t baseline;
    bool                 legacy;
}
lxb_css_property_alignment_t;

typedef lxb_css_property_alignment_t lxb_css_property_align_content_t;
typedef lxb_css_property_alignment_t lxb_css_property_justify_content_t;
typedef lxb_css_property_alignment_t lxb_css_property_align_self_t;
typedef lxb_css_property_alignment_t lxb_css_property_justify_self_t;
typedef lxb_css_property_alignment_t lxb_css_property_align_items_t;
typedef lxb_css_property_alignment_t lxb_css_property_justify_items_t;

/* A place-* shorthand's value (css-align-3 §5.2, §6.3, §7.3): its align-* and justify-* longhands' values. */
typedef struct {
    lxb_css_property_alignment_t align;
    lxb_css_property_alignment_t justify;
}
lxb_css_property_place_t;

typedef lxb_css_property_place_t lxb_css_property_place_content_t;
typedef lxb_css_property_place_t lxb_css_property_place_self_t;
typedef lxb_css_property_place_t lxb_css_property_place_items_t;

typedef struct {
    lxb_css_dominant_baseline_type_t type;
}
lxb_css_property_dominant_baseline_t;

typedef struct {
    lxb_css_baseline_source_type_t type;
}
lxb_css_property_baseline_source_t;

typedef struct {
    lxb_css_alignment_baseline_type_t type;
}
lxb_css_property_alignment_baseline_t;

typedef lxb_css_value_length_percentage_t lxb_css_property_baseline_shift_t;

typedef struct {
    lxb_css_vertical_align_type_t         type;
    lxb_css_property_alignment_baseline_t alignment;
    lxb_css_property_baseline_shift_t     shift;
}
lxb_css_property_vertical_align_t;

typedef lxb_css_value_number_length_percentage_t lxb_css_property_line_height_t;

typedef lxb_css_value_integer_type_t lxb_css_property_z_index_t;

typedef struct {
    lxb_css_direction_type_t type;
}
lxb_css_property_direction_t;

typedef struct {
    lxb_css_unicode_bidi_type_t type;
}
lxb_css_property_unicode_bidi_t;

typedef struct {
    lxb_css_writing_mode_type_t type;
}
lxb_css_property_writing_mode_t;

typedef struct {
    lxb_css_text_orientation_type_t type;
}
lxb_css_property_text_orientation_t;

typedef struct {
    lxb_css_text_combine_upright_type_t type;
     /*
      * If the integer is omitted, it computes to 2.
      * Integers outside the range 2-4 are invalid.
      */
    lxb_css_value_integer_t             digits;
}
lxb_css_property_text_combine_upright_t;

typedef struct {
    lxb_css_overflow_x_type_t type;
}
lxb_css_property_overflow_x_t;

typedef struct {
    lxb_css_overflow_y_type_t type;
}
lxb_css_property_overflow_y_t;

/* css-overflow-3 §3.1's `overflow` shorthand: its two longhands' values. */
typedef struct {
    lxb_css_overflow_x_type_t x;
    lxb_css_overflow_y_type_t y;
}
lxb_css_property_overflow_t;

typedef struct {
    lxb_css_overflow_block_type_t type;
}
lxb_css_property_overflow_block_t;

typedef struct {
    lxb_css_overflow_inline_type_t type;
}
lxb_css_property_overflow_inline_t;

typedef struct {
    lxb_css_text_overflow_type_t type;
    lexbor_str_t                 string;   /* where `type` is LXB_CSS_VALUE__STRING */
}
lxb_css_property_text_overflow_t;

typedef struct {
    lxb_css_text_decoration_line_type_t type;
    lxb_css_text_decoration_line_type_t underline;
    lxb_css_text_decoration_line_type_t overline;
    lxb_css_text_decoration_line_type_t line_through;
    lxb_css_text_decoration_line_type_t blink;
}
lxb_css_property_text_decoration_line_t;

typedef struct {
    lxb_css_text_decoration_style_type_t type;
}
lxb_css_property_text_decoration_style_t;

typedef lxb_css_value_color_t lxb_css_property_text_decoration_color_t;
typedef lxb_css_value_color_t lxb_css_property__webkit_text_fill_color_t;
/* A `<length-percentage>` whose type is LXB_CSS_VALUE_AUTO or, of a thickness, LXB_CSS_VALUE_FROM_FONT for a keyword. */
typedef lxb_css_value_length_percentage_t lxb_css_property_text_decoration_thickness_t;
typedef lxb_css_value_length_percentage_t lxb_css_property_text_underline_offset_t;

/* SVG 2 §13.2 "Specifying paint"'s `<paint>`: `none`, `context-fill`, `context-stroke`, a colour (`_COLOR`), or a
   URL (`_URL`) with an optional fallback of `none` or a colour (`fallback`, LXB_CSS_VALUE__UNDEF when absent), or
   a CSS-wide keyword. `color` holds the colour or the fallback colour; `url` the URL's string, in mraw. */
typedef struct {
    lxb_css_value_type_t  type;
    lxb_css_value_color_t color;
    lexbor_str_t          url;
    lxb_css_value_type_t  fallback;
}
lxb_css_property_fill_t;

typedef lxb_css_property_fill_t lxb_css_property_stroke_t;
typedef lxb_css_value_number_percentage_t lxb_css_property_fill_opacity_t;
typedef lxb_css_value_number_percentage_t lxb_css_property_stroke_opacity_t;
typedef lxb_css_value_number_length_percentage_t lxb_css_property_stroke_width_t;
typedef lxb_css_value_number_length_percentage_t lxb_css_property_stroke_dashoffset_t;
typedef lxb_css_value_number_type_t lxb_css_property_stroke_miterlimit_t;
/* SVG 2 §14.2.4.2's stop properties: `<'color'>` and `<'opacity'>`. */
typedef lxb_css_value_color_t lxb_css_property_stop_color_t;
typedef lxb_css_value_number_percentage_t lxb_css_property_stop_opacity_t;

/* SVG 2 §13.5.6's stroke-dasharray: `none`, a CSS-wide keyword, or `_LIST` with `length` non-negative
   `<length-percentage> | <number>` items in mraw. */
typedef struct {
    lxb_css_value_type_t                      type;
    lxb_css_value_number_length_percentage_t *items;
    size_t                                    length;
}
lxb_css_property_stroke_dasharray_t;

/* css-color-adjust-1 §2.2's color-scheme: `normal`, a CSS-wide keyword, or `_LIST`: `length` schemes in mraw, in
   the order written, each `light`, `dark` or a `<custom-ident>` (`_CUSTOM_IDENT`, its name in `ident`), and
   whether `only` was written. */
typedef struct {
    lxb_css_value_type_t type;
    lexbor_str_t         ident;
}
lxb_css_property_color_scheme_entry_t;

typedef struct {
    lxb_css_value_type_t                   type;
    lxb_css_property_color_scheme_entry_t *items;
    size_t                                 length;
    bool                                   only;
}
lxb_css_property_color_scheme_t;

/* css-lists-3 §3.4 "Text-based Markers: the list-style-type property": `none`, a CSS-wide keyword,
   LXB_CSS_VALUE__COUNTER_STYLE with `counter_style`, or LXB_CSS_VALUE__STRING with `string`, its value in mraw. */
typedef struct {
    lxb_css_value_type_t          type;
    lxb_css_value_counter_style_t counter_style;
    lexbor_str_t                  string;
}
lxb_css_property_list_style_type_t;

/* One item of CSS Generated Content 3 §1's <content-list> or <alt-text>: LXB_CSS_VALUE__STRING or __URL with
   `str`; LXB_CSS_VALUE_COUNTER with the counter's name in `str` and `style` (css-lists-3 §4.8's counter(); type
   LXB_CSS_VALUE__UNDEF where omitted, LXB_CSS_VALUE_NONE for `none`); LXB_CSS_VALUE_COUNTERS with `separator` too;
   or one of the four quote keywords. Strings are in mraw. */
typedef struct {
    lxb_css_value_type_t          type;
    lexbor_str_t                  str;
    lexbor_str_t                  separator;
    lxb_css_value_counter_style_t style;
}
lxb_css_property_content_item_t;

/* CSS Generated Content 3 §1's content: `normal`, `none`, a CSS-wide keyword, or LXB_CSS_VALUE__LIST with
   `length` items and `alt_length` <alt-text> items (0 where no `/` was written), in mraw. */
typedef struct {
    lxb_css_value_type_t             type;
    lxb_css_property_content_item_t *items;
    size_t                           length;
    lxb_css_property_content_item_t *alt;
    size_t                           alt_length;
}
lxb_css_property_content_t;

/* One item of css-lists-3 §4.1 and §4.2's `[ <counter-name> <integer>? ]+`: the name as written (in mraw) and
   its <integer>, LXB_CSS_VALUE__INTEGER clamped to a 32-bit signed integer, or LXB_CSS_VALUE__MATH. An omitted
   <integer> is stored as the property's default (0, or 1 for counter-increment), which is how Chrome 155
   serializes the specified value (`c` reads `c 0`). */
typedef struct {
    lexbor_str_t                 name;
    lxb_css_value_integer_type_t value;
}
lxb_css_property_counter_t;

/* counter-reset, counter-increment and counter-set: `none`, a CSS-wide keyword, or LXB_CSS_VALUE__LIST with
   `length` items in mraw, in the order written (a repeated name is kept: §4.1 honours the last, §4.2 all). */
typedef struct {
    lxb_css_value_type_t        type;
    lxb_css_property_counter_t *items;
    size_t                      length;
}
lxb_css_property_counter_list_t;

typedef lxb_css_property_counter_list_t lxb_css_property_counter_reset_t;
typedef lxb_css_property_counter_list_t lxb_css_property_counter_increment_t;
typedef lxb_css_property_counter_list_t lxb_css_property_counter_set_t;

/* css-content-3 §4.1's quotes: `auto`, `none`, a CSS-wide keyword, or LXB_CSS_VALUE__LIST with `length` strings
   in mraw, an even number of at least two, each pair an opening and a closing mark, outermost first. */
typedef struct {
    lxb_css_value_type_t type;
    lexbor_str_t         *marks;
    size_t               length;
}
lxb_css_property_quotes_t;

/* css-transforms-2 §9 "The perspective-origin Property": a CSS-wide keyword, or LXB_CSS_VALUE__POSITION with
   `position`. */
typedef struct {
    lxb_css_value_type_t     type;
    lxb_css_value_position_t position;
}
lxb_css_property_perspective_origin_t;

/* css-backgrounds-3 §2.6 "Positioning Images: the background-position property": a CSS-wide keyword, or
   LXB_CSS_VALUE__LIST with `length` positions at `items`, in mraw. */
typedef struct {
    lxb_css_value_type_t     type;
    lxb_css_value_position_t *items;
    size_t                   length;
}
lxb_css_property_background_position_t;

typedef struct {
    lxb_css_property_text_decoration_line_t      line;
    lxb_css_property_text_decoration_thickness_t thickness;
    lxb_css_property_text_decoration_style_t     style;
    lxb_css_property_text_decoration_color_t     color;
}
lxb_css_property_text_decoration_t;


LXB_API const lxb_css_entry_data_t *
lxb_css_property_by_name(const lxb_char_t *name, size_t length);

LXB_API const lxb_css_entry_data_t *
lxb_css_property_by_id(uintptr_t id);

/* css-cascade-5 §3.1 "Property Aliasing"'s legacy name aliases, which lxb_css_property_by_name resolves to
   the property they alias: the `i`th as its name and the aliased property's id, or NULL past the last. */
LXB_API const lxb_css_data_t *
lxb_css_property_alias_at(size_t i);

LXB_API const void *
lxb_css_property_initial_by_id(uintptr_t id);

LXB_API void *
lxb_css_property_destroy(lxb_css_memory_t *memory, void *style,
                         lxb_css_property_type_t type, bool self_destroy);

LXB_API lxb_status_t
lxb_css_property_serialize(const void *style, lxb_css_property_type_t type,
                           lexbor_serialize_cb_f cb, void *ctx);

LXB_API lxb_status_t
lxb_css_property_serialize_str(const void *style, lxb_css_property_type_t type,
                               lexbor_mraw_t *mraw, lexbor_str_t *str);

LXB_API lxb_status_t
lxb_css_property_serialize_name(const void *style, lxb_css_property_type_t type,
                                lexbor_serialize_cb_f cb, void *ctx);

LXB_API lxb_status_t
lxb_css_property_serialize_name_str(const void *style, lxb_css_property_type_t type,
                                    lexbor_mraw_t *mraw, lexbor_str_t *str);

/* A keyword row. */

LXB_API void *
lxb_css_property__keyword_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property__keyword_destroy(lxb_css_memory_t *memory,
                                  void *style, bool self_destroy);

LXB_API lxb_status_t
lxb_css_property__keyword_serialize(const void *style,
                                    lexbor_serialize_cb_f cb, void *ctx);

/* _undef. */

LXB_API void *
lxb_css_property__undef_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property__undef_destroy(lxb_css_memory_t *memory,
                                void *style, bool self_destroy);
LXB_API lxb_status_t
lxb_css_property__undef_serialize(const void *style,
                                  lexbor_serialize_cb_f cb, void *ctx);

LXB_API lxb_status_t
lxb_css_property__undef_serialize_name(const void *style,
                                       lexbor_serialize_cb_f cb, void *ctx);

LXB_API lxb_status_t
lxb_css_property__undef_serialize_value(const void *style,
                                        lexbor_serialize_cb_f cb, void *ctx);

/* _custom. */

LXB_API void *
lxb_css_property__custom_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property__custom_destroy(lxb_css_memory_t *memory,
                                 void *style, bool self_destroy);
LXB_API lxb_status_t
lxb_css_property__custom_serialize(const void *style,
                                   lexbor_serialize_cb_f cb, void *ctx);
LXB_API lxb_status_t
lxb_css_property__custom_serialize_name(const void *style,
                                        lexbor_serialize_cb_f cb, void *ctx);
LXB_API lxb_status_t
lxb_css_property__custom_serialize_value(const void *style,
                                         lexbor_serialize_cb_f cb, void *ctx);

/* Display. */

LXB_API void *
lxb_css_property_display_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_display_destroy(lxb_css_memory_t *memory,
                                 void *style, bool self_destroy);
LXB_API lxb_status_t
lxb_css_property_display_serialize(const void *style,
                                   lexbor_serialize_cb_f cb, void *ctx);

/* Order. */

LXB_API void *
lxb_css_property_order_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_order_destroy(lxb_css_memory_t *memory,
                               void *style, bool self_destroy);
LXB_API lxb_status_t
lxb_css_property_order_serialize(const void *style,
                                 lexbor_serialize_cb_f cb, void *ctx);

/* Visibility. */

LXB_API void *
lxb_css_property_visibility_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_visibility_destroy(lxb_css_memory_t *memory,
                                    void *style, bool self_destroy);
LXB_API lxb_status_t
lxb_css_property_visibility_serialize(const void *style,
                                      lexbor_serialize_cb_f cb, void *ctx);

/* Width. */

LXB_API void *
lxb_css_property_width_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_width_destroy(lxb_css_memory_t *memory,
                               void *style, bool self_destroy);
LXB_API lxb_status_t
lxb_css_property_width_serialize(const void *style,
                                 lexbor_serialize_cb_f cb, void *ctx);

/* Height. */

LXB_API void *
lxb_css_property_height_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_height_destroy(lxb_css_memory_t *memory,
                                void *style, bool self_destroy);
LXB_API lxb_status_t
lxb_css_property_height_serialize(const void *style,
                                  lexbor_serialize_cb_f cb, void *ctx);

/* Box-sizing. */

LXB_API void *
lxb_css_property_box_sizing_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_box_sizing_destroy(lxb_css_memory_t *memory,
                                    void *style, bool self_destroy);
LXB_API lxb_status_t
lxb_css_property_box_sizing_serialize(const void *style,
                                      lexbor_serialize_cb_f cb, void *ctx);

/* Min-width. */

LXB_API void *
lxb_css_property_min_width_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_min_width_destroy(lxb_css_memory_t *memory,
                                   void *style, bool self_destroy);
LXB_API lxb_status_t
lxb_css_property_min_width_serialize(const void *style,
                                     lexbor_serialize_cb_f cb, void *ctx);

/* Min-height. */

LXB_API void *
lxb_css_property_min_height_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_min_height_destroy(lxb_css_memory_t *memory,
                                    void *style, bool self_destroy);
LXB_API lxb_status_t
lxb_css_property_min_height_serialize(const void *style,
                                      lexbor_serialize_cb_f cb, void *ctx);

/* Max-width. */

LXB_API void *
lxb_css_property_max_width_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_max_width_destroy(lxb_css_memory_t *memory,
                                   void *style, bool self_destroy);
LXB_API lxb_status_t
lxb_css_property_max_width_serialize(const void *style,
                                     lexbor_serialize_cb_f cb, void *ctx);

/* Max-height. */

LXB_API void *
lxb_css_property_max_height_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_max_height_destroy(lxb_css_memory_t *memory,
                                    void *style, bool self_destroy);
LXB_API lxb_status_t
lxb_css_property_max_height_serialize(const void *style,
                                      lexbor_serialize_cb_f cb, void *ctx);

/* Margin. */

LXB_API void *
lxb_css_property_margin_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_margin_destroy(lxb_css_memory_t *memory,
                                void *style, bool self_destroy);
LXB_API lxb_status_t
lxb_css_property_margin_serialize(const void *style,
                                  lexbor_serialize_cb_f cb, void *ctx);

/* Margin-top. */

LXB_API void *
lxb_css_property_margin_top_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_margin_top_destroy(lxb_css_memory_t *memory,
                                    void *style, bool self_destroy);
LXB_API lxb_status_t
lxb_css_property_margin_top_serialize(const void *style,
                                      lexbor_serialize_cb_f cb, void *ctx);

/* Margin-right. */

LXB_API void *
lxb_css_property_margin_right_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_margin_right_destroy(lxb_css_memory_t *memory,
                                      void *style, bool self_destroy);
LXB_API lxb_status_t
lxb_css_property_margin_right_serialize(const void *style,
                                        lexbor_serialize_cb_f cb, void *ctx);

/* Margin-bottom. */

LXB_API void *
lxb_css_property_margin_bottom_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_margin_bottom_destroy(lxb_css_memory_t *memory,
                                       void *style, bool self_destroy);
LXB_API lxb_status_t
lxb_css_property_margin_bottom_serialize(const void *style,
                                         lexbor_serialize_cb_f cb, void *ctx);

/* Margin-left. */

LXB_API void *
lxb_css_property_margin_left_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_margin_left_destroy(lxb_css_memory_t *memory,
                                     void *style, bool self_destroy);
LXB_API lxb_status_t
lxb_css_property_margin_left_serialize(const void *style,
                                       lexbor_serialize_cb_f cb, void *ctx);

/* Padding. */

LXB_API void *
lxb_css_property_padding_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_padding_destroy(lxb_css_memory_t *memory,
                                 void *style, bool self_destroy);
LXB_API lxb_status_t
lxb_css_property_padding_serialize(const void *style,
                                   lexbor_serialize_cb_f cb, void *ctx);

/* Padding-top. */

LXB_API void *
lxb_css_property_padding_top_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_padding_top_destroy(lxb_css_memory_t *memory,
                                     void *style, bool self_destroy);
LXB_API lxb_status_t
lxb_css_property_padding_top_serialize(const void *style,
                                       lexbor_serialize_cb_f cb, void *ctx);

/* Padding-right. */

LXB_API void *
lxb_css_property_padding_right_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_padding_right_destroy(lxb_css_memory_t *memory,
                                       void *style, bool self_destroy);
LXB_API lxb_status_t
lxb_css_property_padding_right_serialize(const void *style,
                                         lexbor_serialize_cb_f cb, void *ctx);

/* Padding-bottom. */

LXB_API void *
lxb_css_property_padding_bottom_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_padding_bottom_destroy(lxb_css_memory_t *memory,
                                        void *style, bool self_destroy);
LXB_API lxb_status_t
lxb_css_property_padding_bottom_serialize(const void *style,
                                          lexbor_serialize_cb_f cb, void *ctx);

/* Padding-left. */

LXB_API void *
lxb_css_property_padding_left_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_padding_left_destroy(lxb_css_memory_t *memory,
                                      void *style, bool self_destroy);
LXB_API lxb_status_t
lxb_css_property_padding_left_serialize(const void *style,
                                        lexbor_serialize_cb_f cb, void *ctx);

/* Border. */

LXB_API void *
lxb_css_property_border_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_border_destroy(lxb_css_memory_t *memory,
                                void *style, bool self_destroy);
LXB_API lxb_status_t
lxb_css_property_border_serialize(const void *style,
                                  lexbor_serialize_cb_f cb, void *ctx);

/* Border-top. */

LXB_API void *
lxb_css_property_border_top_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_border_top_destroy(lxb_css_memory_t *memory,
                                    void *style, bool self_destroy);
LXB_API lxb_status_t
lxb_css_property_border_top_serialize(const void *style,
                                      lexbor_serialize_cb_f cb, void *ctx);

/* Border-right. */

LXB_API void *
lxb_css_property_border_right_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_border_right_destroy(lxb_css_memory_t *memory,
                                      void *style, bool self_destroy);
LXB_API lxb_status_t
lxb_css_property_border_right_serialize(const void *style,
                                        lexbor_serialize_cb_f cb, void *ctx);

/* Border-bottom. */

LXB_API void *
lxb_css_property_border_bottom_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_border_bottom_destroy(lxb_css_memory_t *memory,
                                       void *style, bool self_destroy);
LXB_API lxb_status_t
lxb_css_property_border_bottom_serialize(const void *style,
                                         lexbor_serialize_cb_f cb, void *ctx);

/* Border-left. */

LXB_API void *
lxb_css_property_border_left_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_border_left_destroy(lxb_css_memory_t *memory,
                                     void *style, bool self_destroy);
LXB_API lxb_status_t
lxb_css_property_border_left_serialize(const void *style,
                                       lexbor_serialize_cb_f cb, void *ctx);

/* Border-top-color. */

LXB_API void *
lxb_css_property_border_top_color_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_border_top_color_destroy(lxb_css_memory_t *memory,
                                          void *style, bool self_destroy);
LXB_API lxb_status_t
lxb_css_property_border_top_color_serialize(const void *style,
                                            lexbor_serialize_cb_f cb, void *ctx);

/* Border-right-color. */

LXB_API void *
lxb_css_property_border_right_color_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_border_right_color_destroy(lxb_css_memory_t *memory,
                                            void *style, bool self_destroy);
LXB_API lxb_status_t
lxb_css_property_border_right_color_serialize(const void *style,
                                              lexbor_serialize_cb_f cb, void *ctx);

/* Border-bottom-color. */

LXB_API void *
lxb_css_property_border_bottom_color_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_border_bottom_color_destroy(lxb_css_memory_t *memory,
                                             void *style, bool self_destroy);
LXB_API lxb_status_t
lxb_css_property_border_bottom_color_serialize(const void *style,
                                               lexbor_serialize_cb_f cb, void *ctx);

/* Border-left-color. */

LXB_API void *
lxb_css_property_border_left_color_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_border_left_color_destroy(lxb_css_memory_t *memory,
                                           void *style, bool self_destroy);
LXB_API lxb_status_t
lxb_css_property_border_left_color_serialize(const void *style,
                                             lexbor_serialize_cb_f cb, void *ctx);

/* Outline-color, outline-width, outline-offset. */

LXB_API void *
lxb_css_property_outline_color_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_outline_color_destroy(lxb_css_memory_t *memory,
                                       void *style, bool self_destroy);

LXB_API lxb_status_t
lxb_css_property_outline_color_serialize(const void *style,
                                         lexbor_serialize_cb_f cb, void *ctx);

LXB_API void *
lxb_css_property_outline_width_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_outline_width_destroy(lxb_css_memory_t *memory,
                                       void *style, bool self_destroy);

LXB_API lxb_status_t
lxb_css_property_outline_width_serialize(const void *style,
                                         lexbor_serialize_cb_f cb, void *ctx);

LXB_API void *
lxb_css_property_outline_offset_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_outline_offset_destroy(lxb_css_memory_t *memory,
                                        void *style, bool self_destroy);

LXB_API lxb_status_t
lxb_css_property_outline_offset_serialize(const void *style,
                                          lexbor_serialize_cb_f cb, void *ctx);

/* Border-top-left-radius. */

LXB_API void *
lxb_css_property_border_top_left_radius_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_border_top_left_radius_destroy(lxb_css_memory_t *memory,
                                                void *style, bool self_destroy);

LXB_API lxb_status_t
lxb_css_property_border_top_left_radius_serialize(const void *style,
                                                  lexbor_serialize_cb_f cb, void *ctx);

/* Border-top-right-radius. */

LXB_API void *
lxb_css_property_border_top_right_radius_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_border_top_right_radius_destroy(lxb_css_memory_t *memory,
                                                 void *style, bool self_destroy);

LXB_API lxb_status_t
lxb_css_property_border_top_right_radius_serialize(const void *style,
                                                   lexbor_serialize_cb_f cb, void *ctx);

/* Border-bottom-right-radius. */

LXB_API void *
lxb_css_property_border_bottom_right_radius_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_border_bottom_right_radius_destroy(lxb_css_memory_t *memory,
                                                    void *style, bool self_destroy);

LXB_API lxb_status_t
lxb_css_property_border_bottom_right_radius_serialize(const void *style,
                                                      lexbor_serialize_cb_f cb, void *ctx);

/* Border-bottom-left-radius. */

LXB_API void *
lxb_css_property_border_bottom_left_radius_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_border_bottom_left_radius_destroy(lxb_css_memory_t *memory,
                                                   void *style, bool self_destroy);

LXB_API lxb_status_t
lxb_css_property_border_bottom_left_radius_serialize(const void *style,
                                                     lexbor_serialize_cb_f cb, void *ctx);

/* Border-radius. */

LXB_API void *
lxb_css_property_border_radius_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_border_radius_destroy(lxb_css_memory_t *memory,
                                       void *style, bool self_destroy);

LXB_API lxb_status_t
lxb_css_property_border_radius_serialize(const void *style,
                                         lexbor_serialize_cb_f cb, void *ctx);

LXB_API void *
lxb_css_property_border_radius_longhand(lxb_css_memory_t *memory, const void *style,
                                        size_t index);

LXB_API lxb_status_t
lxb_css_property_border_radius_compose(lxb_css_memory_t *memory,
                                       const void *const *values, void **out);

/* Background-color. */

LXB_API void *
lxb_css_property_background_color_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_background_color_destroy(lxb_css_memory_t *memory,
                                          void *style, bool self_destroy);
LXB_API lxb_status_t
lxb_css_property_background_color_serialize(const void *style,
                                            lexbor_serialize_cb_f cb, void *ctx);

/* Color. */

LXB_API void *
lxb_css_property_color_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_color_destroy(lxb_css_memory_t *memory,
                               void *style, bool self_destroy);
LXB_API lxb_status_t
lxb_css_property_color_serialize(const void *style,
                                 lexbor_serialize_cb_f cb, void *ctx);

/* Opacity. */

LXB_API void *
lxb_css_property_opacity_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_opacity_destroy(lxb_css_memory_t *memory,
                                 void *style, bool self_destroy);
LXB_API lxb_status_t
lxb_css_property_opacity_serialize(const void *style,
                                   lexbor_serialize_cb_f cb, void *ctx);

/* Position. */

LXB_API void *
lxb_css_property_position_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_position_destroy(lxb_css_memory_t *memory,
                                  void *style, bool self_destroy);
LXB_API lxb_status_t
lxb_css_property_position_serialize(const void *style,
                                    lexbor_serialize_cb_f cb, void *ctx);

/* Top. */

LXB_API void *
lxb_css_property_top_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_top_destroy(lxb_css_memory_t *memory,
                             void *style, bool self_destroy);
LXB_API lxb_status_t
lxb_css_property_top_serialize(const void *style,
                               lexbor_serialize_cb_f cb, void *ctx);

/* Right. */

LXB_API void *
lxb_css_property_right_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_right_destroy(lxb_css_memory_t *memory,
                               void *style, bool self_destroy);
LXB_API lxb_status_t
lxb_css_property_right_serialize(const void *style,
                                 lexbor_serialize_cb_f cb, void *ctx);

/* Bottom. */

LXB_API void *
lxb_css_property_bottom_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_bottom_destroy(lxb_css_memory_t *memory,
                                void *style, bool self_destroy);
LXB_API lxb_status_t
lxb_css_property_bottom_serialize(const void *style,
                                  lexbor_serialize_cb_f cb, void *ctx);

/* Left. */

LXB_API void *
lxb_css_property_left_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_left_destroy(lxb_css_memory_t *memory,
                              void *style, bool self_destroy);
LXB_API lxb_status_t
lxb_css_property_left_serialize(const void *style,
                                lexbor_serialize_cb_f cb, void *ctx);

/* Margin-block-start. */

LXB_API void *
lxb_css_property_margin_block_start_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_margin_block_start_destroy(lxb_css_memory_t *memory,
                                            void *style, bool self_destroy);
LXB_API lxb_status_t
lxb_css_property_margin_block_start_serialize(const void *style,
                                              lexbor_serialize_cb_f cb, void *ctx);

/* Margin-block-end. */

LXB_API void *
lxb_css_property_margin_block_end_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_margin_block_end_destroy(lxb_css_memory_t *memory,
                                          void *style, bool self_destroy);
LXB_API lxb_status_t
lxb_css_property_margin_block_end_serialize(const void *style,
                                            lexbor_serialize_cb_f cb, void *ctx);

/* Margin-inline-start. */

LXB_API void *
lxb_css_property_margin_inline_start_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_margin_inline_start_destroy(lxb_css_memory_t *memory,
                                             void *style, bool self_destroy);
LXB_API lxb_status_t
lxb_css_property_margin_inline_start_serialize(const void *style,
                                               lexbor_serialize_cb_f cb, void *ctx);

/* Margin-inline-end. */

LXB_API void *
lxb_css_property_margin_inline_end_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_margin_inline_end_destroy(lxb_css_memory_t *memory,
                                           void *style, bool self_destroy);
LXB_API lxb_status_t
lxb_css_property_margin_inline_end_serialize(const void *style,
                                             lexbor_serialize_cb_f cb, void *ctx);

/* Padding-block-start. */

LXB_API void *
lxb_css_property_padding_block_start_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_padding_block_start_destroy(lxb_css_memory_t *memory,
                                             void *style, bool self_destroy);
LXB_API lxb_status_t
lxb_css_property_padding_block_start_serialize(const void *style,
                                               lexbor_serialize_cb_f cb, void *ctx);

/* Padding-block-end. */

LXB_API void *
lxb_css_property_padding_block_end_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_padding_block_end_destroy(lxb_css_memory_t *memory,
                                           void *style, bool self_destroy);
LXB_API lxb_status_t
lxb_css_property_padding_block_end_serialize(const void *style,
                                             lexbor_serialize_cb_f cb, void *ctx);

/* Padding-inline-start. */

LXB_API void *
lxb_css_property_padding_inline_start_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_padding_inline_start_destroy(lxb_css_memory_t *memory,
                                              void *style, bool self_destroy);
LXB_API lxb_status_t
lxb_css_property_padding_inline_start_serialize(const void *style,
                                                lexbor_serialize_cb_f cb, void *ctx);

/* Padding-inline-end. */

LXB_API void *
lxb_css_property_padding_inline_end_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_padding_inline_end_destroy(lxb_css_memory_t *memory,
                                            void *style, bool self_destroy);
LXB_API lxb_status_t
lxb_css_property_padding_inline_end_serialize(const void *style,
                                              lexbor_serialize_cb_f cb, void *ctx);

/* Inline-size. */

LXB_API void *
lxb_css_property_inline_size_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_inline_size_destroy(lxb_css_memory_t *memory,
                                     void *style, bool self_destroy);
LXB_API lxb_status_t
lxb_css_property_inline_size_serialize(const void *style,
                                       lexbor_serialize_cb_f cb, void *ctx);

/* Block-size. */

LXB_API void *
lxb_css_property_block_size_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_block_size_destroy(lxb_css_memory_t *memory,
                                    void *style, bool self_destroy);
LXB_API lxb_status_t
lxb_css_property_block_size_serialize(const void *style,
                                      lexbor_serialize_cb_f cb, void *ctx);

/* Min-inline-size. */

LXB_API void *
lxb_css_property_min_inline_size_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_min_inline_size_destroy(lxb_css_memory_t *memory,
                                         void *style, bool self_destroy);
LXB_API lxb_status_t
lxb_css_property_min_inline_size_serialize(const void *style,
                                           lexbor_serialize_cb_f cb, void *ctx);

/* Min-block-size. */

LXB_API void *
lxb_css_property_min_block_size_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_min_block_size_destroy(lxb_css_memory_t *memory,
                                        void *style, bool self_destroy);
LXB_API lxb_status_t
lxb_css_property_min_block_size_serialize(const void *style,
                                          lexbor_serialize_cb_f cb, void *ctx);

/* Max-inline-size. */

LXB_API void *
lxb_css_property_max_inline_size_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_max_inline_size_destroy(lxb_css_memory_t *memory,
                                         void *style, bool self_destroy);
LXB_API lxb_status_t
lxb_css_property_max_inline_size_serialize(const void *style,
                                           lexbor_serialize_cb_f cb, void *ctx);

/* Max-block-size. */

LXB_API void *
lxb_css_property_max_block_size_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_max_block_size_destroy(lxb_css_memory_t *memory,
                                        void *style, bool self_destroy);
LXB_API lxb_status_t
lxb_css_property_max_block_size_serialize(const void *style,
                                          lexbor_serialize_cb_f cb, void *ctx);

/* Inset-block-start. */

LXB_API void *
lxb_css_property_inset_block_start_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_inset_block_start_destroy(lxb_css_memory_t *memory,
                                           void *style, bool self_destroy);
LXB_API lxb_status_t
lxb_css_property_inset_block_start_serialize(const void *style,
                                             lexbor_serialize_cb_f cb, void *ctx);

/* Inset-inline-start. */

LXB_API void *
lxb_css_property_inset_inline_start_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_inset_inline_start_destroy(lxb_css_memory_t *memory,
                                            void *style, bool self_destroy);
LXB_API lxb_status_t
lxb_css_property_inset_inline_start_serialize(const void *style,
                                              lexbor_serialize_cb_f cb, void *ctx);

/* Inset-block-end. */

LXB_API void *
lxb_css_property_inset_block_end_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_inset_block_end_destroy(lxb_css_memory_t *memory,
                                         void *style, bool self_destroy);
LXB_API lxb_status_t
lxb_css_property_inset_block_end_serialize(const void *style,
                                           lexbor_serialize_cb_f cb, void *ctx);

/* Inset-inline-end. */

LXB_API void *
lxb_css_property_inset_inline_end_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_inset_inline_end_destroy(lxb_css_memory_t *memory,
                                          void *style, bool self_destroy);
LXB_API lxb_status_t
lxb_css_property_inset_inline_end_serialize(const void *style,
                                            lexbor_serialize_cb_f cb, void *ctx);

/* Column-width, column-count, column-height and columns. */

LXB_API void *
lxb_css_property_column_width_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_column_width_destroy(lxb_css_memory_t *memory,
                                       void *property, bool self_destroy);

LXB_API lxb_status_t
lxb_css_property_column_width_serialize(const void *property,
                                         lexbor_serialize_cb_f cb, void *ctx);

LXB_API void *
lxb_css_property__webkit_box_flex_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property__webkit_box_flex_destroy(lxb_css_memory_t *memory,
                                       void *property, bool self_destroy);

LXB_API lxb_status_t
lxb_css_property__webkit_box_flex_serialize(const void *property,
                                         lexbor_serialize_cb_f cb, void *ctx);

LXB_API void *
lxb_css_property__webkit_box_ordinal_group_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property__webkit_box_ordinal_group_destroy(lxb_css_memory_t *memory,
                                       void *property, bool self_destroy);

LXB_API lxb_status_t
lxb_css_property__webkit_box_ordinal_group_serialize(const void *property,
                                         lexbor_serialize_cb_f cb, void *ctx);

LXB_API void *
lxb_css_property__webkit_line_clamp_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property__webkit_line_clamp_destroy(lxb_css_memory_t *memory,
                                       void *property, bool self_destroy);

LXB_API lxb_status_t
lxb_css_property__webkit_line_clamp_serialize(const void *property,
                                         lexbor_serialize_cb_f cb, void *ctx);

LXB_API void *
lxb_css_property_column_count_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_column_count_destroy(lxb_css_memory_t *memory,
                                       void *property, bool self_destroy);

LXB_API lxb_status_t
lxb_css_property_column_count_serialize(const void *property,
                                         lexbor_serialize_cb_f cb, void *ctx);

LXB_API void *
lxb_css_property_column_height_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_column_height_destroy(lxb_css_memory_t *memory,
                                       void *property, bool self_destroy);

LXB_API lxb_status_t
lxb_css_property_column_height_serialize(const void *property,
                                         lexbor_serialize_cb_f cb, void *ctx);

LXB_API void *
lxb_css_property_columns_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_columns_destroy(lxb_css_memory_t *memory,
                                       void *property, bool self_destroy);

LXB_API lxb_status_t
lxb_css_property_columns_serialize(const void *property,
                                         lexbor_serialize_cb_f cb, void *ctx);

LXB_API void *
lxb_css_property_columns_longhand(lxb_css_memory_t *memory, const void *style, size_t index);

LXB_API lxb_status_t
lxb_css_property_columns_compose(lxb_css_memory_t *memory, const void *const *values, void **out);

/* Text-justify. */

LXB_API void *
lxb_css_property_text_justify_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_text_justify_destroy(lxb_css_memory_t *memory,
                                      void *style, bool self_destroy);

LXB_API lxb_status_t
lxb_css_property_text_justify_serialize(const void *style,
                                        lexbor_serialize_cb_f cb, void *ctx);

/* Text-indent. */

LXB_API void *
lxb_css_property_text_indent_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_text_indent_destroy(lxb_css_memory_t *memory,
                                     void *style, bool self_destroy);

LXB_API lxb_status_t
lxb_css_property_text_indent_serialize(const void *style,
                                       lexbor_serialize_cb_f cb, void *ctx);

/* White-space. */

LXB_API void *
lxb_css_property_white_space_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_white_space_destroy(lxb_css_memory_t *memory,
                                     void *style, bool self_destroy);

LXB_API lxb_status_t
lxb_css_property_white_space_serialize(const void *style,
                                       lexbor_serialize_cb_f cb, void *ctx);

LXB_API void *
lxb_css_property_white_space_longhand(lxb_css_memory_t *memory,
                                      const void *style, size_t index);

LXB_API lxb_status_t
lxb_css_property_white_space_compose(lxb_css_memory_t *memory,
                                     const void *const *values, void **out);

/* Text-wrap. */

LXB_API void *
lxb_css_property_text_wrap_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_text_wrap_destroy(lxb_css_memory_t *memory,
                                   void *style, bool self_destroy);

LXB_API lxb_status_t
lxb_css_property_text_wrap_serialize(const void *style,
                                     lexbor_serialize_cb_f cb, void *ctx);

LXB_API void *
lxb_css_property_text_wrap_longhand(lxb_css_memory_t *memory,
                                    const void *style, size_t index);

LXB_API lxb_status_t
lxb_css_property_text_wrap_compose(lxb_css_memory_t *memory,
                                   const void *const *values, void **out);

/* Tab-size. */

LXB_API void *
lxb_css_property_tab_size_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_tab_size_destroy(lxb_css_memory_t *memory,
                                  void *style, bool self_destroy);

LXB_API lxb_status_t
lxb_css_property_tab_size_serialize(const void *style,
                                    lexbor_serialize_cb_f cb, void *ctx);

/* Word-break. */

LXB_API void *
lxb_css_property_word_break_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_word_break_destroy(lxb_css_memory_t *memory,
                                    void *style, bool self_destroy);

LXB_API lxb_status_t
lxb_css_property_word_break_serialize(const void *style,
                                      lexbor_serialize_cb_f cb, void *ctx);

/* Line-break. */

LXB_API void *
lxb_css_property_line_break_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_line_break_destroy(lxb_css_memory_t *memory,
                                    void *style, bool self_destroy);

LXB_API lxb_status_t
lxb_css_property_line_break_serialize(const void *style,
                                      lexbor_serialize_cb_f cb, void *ctx);

/* Hyphens. */

LXB_API void *
lxb_css_property_hyphens_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_hyphens_destroy(lxb_css_memory_t *memory,
                                 void *style, bool self_destroy);

LXB_API lxb_status_t
lxb_css_property_hyphens_serialize(const void *style,
                                   lexbor_serialize_cb_f cb, void *ctx);

/* Overflow-wrap. */

LXB_API void *
lxb_css_property_overflow_wrap_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_overflow_wrap_destroy(lxb_css_memory_t *memory,
                                       void *style, bool self_destroy);

LXB_API lxb_status_t
lxb_css_property_overflow_wrap_serialize(const void *style,
                                         lexbor_serialize_cb_f cb, void *ctx);

/* Word-spacing. */

LXB_API void *
lxb_css_property_word_spacing_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_word_spacing_destroy(lxb_css_memory_t *memory,
                                      void *style, bool self_destroy);

LXB_API lxb_status_t
lxb_css_property_word_spacing_serialize(const void *style,
                                        lexbor_serialize_cb_f cb, void *ctx);

/* Letter-spacing. */

LXB_API void *
lxb_css_property_letter_spacing_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_letter_spacing_destroy(lxb_css_memory_t *memory,
                                        void *style, bool self_destroy);

LXB_API lxb_status_t
lxb_css_property_letter_spacing_serialize(const void *style,
                                          lexbor_serialize_cb_f cb, void *ctx);

/* Hanging-punctuation. */

LXB_API void *
lxb_css_property_hanging_punctuation_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_hanging_punctuation_destroy(lxb_css_memory_t *memory,
                                             void *style, bool self_destroy);

LXB_API lxb_status_t
lxb_css_property_hanging_punctuation_serialize(const void *style,
                                               lexbor_serialize_cb_f cb, void *ctx);

/* Font-family. */

LXB_API void *
lxb_css_property_font_family_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_font_family_destroy(lxb_css_memory_t *memory,
                                     void *style, bool self_destroy);

LXB_API lxb_status_t
lxb_css_property_font_family_serialize(const void *style,
                                       lexbor_serialize_cb_f cb, void *ctx);

/* Font-weight. */

LXB_API void *
lxb_css_property_font_weight_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_font_weight_destroy(lxb_css_memory_t *memory,
                                     void *style, bool self_destroy);

LXB_API lxb_status_t
lxb_css_property_font_weight_serialize(const void *style,
                                       lexbor_serialize_cb_f cb, void *ctx);

/* Font-stretch. */

LXB_API void *
lxb_css_property_font_stretch_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_font_stretch_destroy(lxb_css_memory_t *memory,
                                      void *style, bool self_destroy);

LXB_API lxb_status_t
lxb_css_property_font_stretch_serialize(const void *style,
                                        lexbor_serialize_cb_f cb, void *ctx);

/* Font-style. */

LXB_API void *
lxb_css_property_font_style_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_font_style_destroy(lxb_css_memory_t *memory,
                                    void *style, bool self_destroy);

LXB_API lxb_status_t
lxb_css_property_font_style_serialize(const void *style,
                                      lexbor_serialize_cb_f cb, void *ctx);

/* Font-size. */

LXB_API void *
lxb_css_property_font_size_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_font_size_destroy(lxb_css_memory_t *memory,
                                   void *style, bool self_destroy);

LXB_API lxb_status_t
lxb_css_property_font_size_serialize(const void *style,
                                     lexbor_serialize_cb_f cb, void *ctx);

/* Flex-direction. */

LXB_API void *
lxb_css_property_flex_direction_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_flex_direction_destroy(lxb_css_memory_t *memory,
                                        void *style, bool self_destroy);

LXB_API lxb_status_t
lxb_css_property_flex_direction_serialize(const void *style,
                                          lexbor_serialize_cb_f cb, void *ctx);

/* Flex-wrap. */

LXB_API void *
lxb_css_property_flex_wrap_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_flex_wrap_destroy(lxb_css_memory_t *memory,
                                   void *style, bool self_destroy);

LXB_API lxb_status_t
lxb_css_property_flex_wrap_serialize(const void *style,
                                     lexbor_serialize_cb_f cb, void *ctx);

/* Flex-flow. */

LXB_API void *
lxb_css_property_flex_flow_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_flex_flow_destroy(lxb_css_memory_t *memory,
                                   void *style, bool self_destroy);

LXB_API lxb_status_t
lxb_css_property_flex_flow_serialize(const void *style,
                                     lexbor_serialize_cb_f cb, void *ctx);

LXB_API void *
lxb_css_property_flex_flow_longhand(lxb_css_memory_t *memory, const void *style,
                                    size_t index);

LXB_API lxb_status_t
lxb_css_property_flex_flow_compose(lxb_css_memory_t *memory,
                                   const void *const *values, void **out);

/* Flex. */

LXB_API void *
lxb_css_property_flex_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_flex_destroy(lxb_css_memory_t *memory,
                              void *style, bool self_destroy);

LXB_API lxb_status_t
lxb_css_property_flex_serialize(const void *style,
                                lexbor_serialize_cb_f cb, void *ctx);

/* Flex-grow. */

LXB_API void *
lxb_css_property_flex_grow_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_flex_grow_destroy(lxb_css_memory_t *memory,
                                   void *style, bool self_destroy);

LXB_API lxb_status_t
lxb_css_property_flex_grow_serialize(const void *style,
                                     lexbor_serialize_cb_f cb, void *ctx);

/* Flex-shrink. */

LXB_API void *
lxb_css_property_flex_shrink_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_flex_shrink_destroy(lxb_css_memory_t *memory,
                                     void *style, bool self_destroy);

LXB_API lxb_status_t
lxb_css_property_flex_shrink_serialize(const void *style,
                                       lexbor_serialize_cb_f cb, void *ctx);

/* Flex-basis. */

LXB_API void *
lxb_css_property_flex_basis_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_flex_basis_destroy(lxb_css_memory_t *memory,
                                    void *style, bool self_destroy);

LXB_API lxb_status_t
lxb_css_property_flex_basis_serialize(const void *style,
                                      lexbor_serialize_cb_f cb, void *ctx);

/* Align-content. */

LXB_API void *
lxb_css_property_align_content_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_align_content_destroy(lxb_css_memory_t *memory,
                                void *style, bool self_destroy);

LXB_API lxb_status_t
lxb_css_property_align_content_serialize(const void *style,
                                  lexbor_serialize_cb_f cb, void *ctx);

/* Justify-content. */

LXB_API void *
lxb_css_property_justify_content_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_justify_content_destroy(lxb_css_memory_t *memory,
                                  void *style, bool self_destroy);

LXB_API lxb_status_t
lxb_css_property_justify_content_serialize(const void *style,
                                    lexbor_serialize_cb_f cb, void *ctx);

/* Align-self. */

LXB_API void *
lxb_css_property_align_self_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_align_self_destroy(lxb_css_memory_t *memory,
                             void *style, bool self_destroy);

LXB_API lxb_status_t
lxb_css_property_align_self_serialize(const void *style,
                               lexbor_serialize_cb_f cb, void *ctx);

/* Justify-self. */

LXB_API void *
lxb_css_property_justify_self_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_justify_self_destroy(lxb_css_memory_t *memory,
                               void *style, bool self_destroy);

LXB_API lxb_status_t
lxb_css_property_justify_self_serialize(const void *style,
                                 lexbor_serialize_cb_f cb, void *ctx);

/* Align-items. */

LXB_API void *
lxb_css_property_align_items_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_align_items_destroy(lxb_css_memory_t *memory,
                              void *style, bool self_destroy);

LXB_API lxb_status_t
lxb_css_property_align_items_serialize(const void *style,
                                lexbor_serialize_cb_f cb, void *ctx);

/* Justify-items. */

LXB_API void *
lxb_css_property_justify_items_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_justify_items_destroy(lxb_css_memory_t *memory,
                                void *style, bool self_destroy);

LXB_API lxb_status_t
lxb_css_property_justify_items_serialize(const void *style,
                                  lexbor_serialize_cb_f cb, void *ctx);

/* Place-content. */

LXB_API void *
lxb_css_property_place_content_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_place_content_destroy(lxb_css_memory_t *memory,
                                void *style, bool self_destroy);

LXB_API lxb_status_t
lxb_css_property_place_content_serialize(const void *style,
                                  lexbor_serialize_cb_f cb, void *ctx);

LXB_API void *
lxb_css_property_place_content_longhand(lxb_css_memory_t *memory, const void *style,
                                 size_t index);

LXB_API lxb_status_t
lxb_css_property_place_content_compose(lxb_css_memory_t *memory,
                                const void *const *values, void **out);

/* Place-self. */

LXB_API void *
lxb_css_property_place_self_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_place_self_destroy(lxb_css_memory_t *memory,
                             void *style, bool self_destroy);

LXB_API lxb_status_t
lxb_css_property_place_self_serialize(const void *style,
                               lexbor_serialize_cb_f cb, void *ctx);

LXB_API void *
lxb_css_property_place_self_longhand(lxb_css_memory_t *memory, const void *style,
                              size_t index);

LXB_API lxb_status_t
lxb_css_property_place_self_compose(lxb_css_memory_t *memory,
                             const void *const *values, void **out);

/* Place-items. */

LXB_API void *
lxb_css_property_place_items_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_place_items_destroy(lxb_css_memory_t *memory,
                              void *style, bool self_destroy);

LXB_API lxb_status_t
lxb_css_property_place_items_serialize(const void *style,
                                lexbor_serialize_cb_f cb, void *ctx);

LXB_API void *
lxb_css_property_place_items_longhand(lxb_css_memory_t *memory, const void *style,
                               size_t index);

LXB_API lxb_status_t
lxb_css_property_place_items_compose(lxb_css_memory_t *memory,
                              const void *const *values, void **out);

/* Dominant-baseline. */

LXB_API void *
lxb_css_property_dominant_baseline_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_dominant_baseline_destroy(lxb_css_memory_t *memory,
                                           void *style, bool self_destroy);

LXB_API lxb_status_t
lxb_css_property_dominant_baseline_serialize(const void *style,
                                             lexbor_serialize_cb_f cb, void *ctx);

/* Vertical-align. */

LXB_API void *
lxb_css_property_vertical_align_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_vertical_align_destroy(lxb_css_memory_t *memory,
                                        void *style, bool self_destroy);

LXB_API lxb_status_t
lxb_css_property_vertical_align_serialize(const void *style,
                                          lexbor_serialize_cb_f cb, void *ctx);

/* Baseline-source. */

LXB_API void *
lxb_css_property_baseline_source_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_baseline_source_destroy(lxb_css_memory_t *memory,
                                         void *style, bool self_destroy);

LXB_API lxb_status_t
lxb_css_property_baseline_source_serialize(const void *style,
                                           lexbor_serialize_cb_f cb, void *ctx);

/* Alignment-baseline. */

LXB_API void *
lxb_css_property_alignment_baseline_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_alignment_baseline_destroy(lxb_css_memory_t *memory,
                                            void *style, bool self_destroy);

LXB_API lxb_status_t
lxb_css_property_alignment_baseline_serialize(const void *style,
                                              lexbor_serialize_cb_f cb, void *ctx);

/* Baseline-shift. */

LXB_API void *
lxb_css_property_baseline_shift_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_baseline_shift_destroy(lxb_css_memory_t *memory,
                                        void *style, bool self_destroy);

LXB_API lxb_status_t
lxb_css_property_baseline_shift_serialize(const void *style,
                                          lexbor_serialize_cb_f cb, void *ctx);

/* Line-height. */

LXB_API void *
lxb_css_property_line_height_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_line_height_destroy(lxb_css_memory_t *memory,
                                     void *style, bool self_destroy);

LXB_API lxb_status_t
lxb_css_property_line_height_serialize(const void *style,
                                       lexbor_serialize_cb_f cb, void *ctx);

/* Z-index. */

LXB_API void *
lxb_css_property_z_index_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_z_index_destroy(lxb_css_memory_t *memory,
                                 void *style, bool self_destroy);

LXB_API lxb_status_t
lxb_css_property_z_index_serialize(const void *style,
                                   lexbor_serialize_cb_f cb, void *ctx);

/* Direction. */

LXB_API void *
lxb_css_property_direction_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_direction_destroy(lxb_css_memory_t *memory,
                                   void *style, bool self_destroy);

LXB_API lxb_status_t
lxb_css_property_direction_serialize(const void *style,
                                     lexbor_serialize_cb_f cb, void *ctx);

/* Unicode-bidi. */

LXB_API void *
lxb_css_property_unicode_bidi_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_unicode_bidi_destroy(lxb_css_memory_t *memory,
                                      void *style, bool self_destroy);

LXB_API lxb_status_t
lxb_css_property_unicode_bidi_serialize(const void *style,
                                        lexbor_serialize_cb_f cb, void *ctx);

/* Writing-mode. */

LXB_API void *
lxb_css_property_writing_mode_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_writing_mode_destroy(lxb_css_memory_t *memory,
                                      void *style, bool self_destroy);

LXB_API lxb_status_t
lxb_css_property_writing_mode_serialize(const void *style,
                                        lexbor_serialize_cb_f cb, void *ctx);

/* Text-orientation. */

LXB_API void *
lxb_css_property_text_orientation_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_text_orientation_destroy(lxb_css_memory_t *memory,
                                          void *style, bool self_destroy);

LXB_API lxb_status_t
lxb_css_property_text_orientation_serialize(const void *style,
                                            lexbor_serialize_cb_f cb, void *ctx);

/* Text-combine-upright. */

LXB_API void *
lxb_css_property_text_combine_upright_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_text_combine_upright_destroy(lxb_css_memory_t *memory,
                                              void *style, bool self_destroy);

LXB_API lxb_status_t
lxb_css_property_text_combine_upright_serialize(const void *style,
                                                lexbor_serialize_cb_f cb, void *ctx);

/* Overflow-x. */

LXB_API void *
lxb_css_property_overflow_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_overflow_destroy(lxb_css_memory_t *memory,
                                  void *style, bool self_destroy);

LXB_API lxb_status_t
lxb_css_property_overflow_serialize(const void *style,
                                    lexbor_serialize_cb_f cb, void *ctx);

LXB_API void *
lxb_css_property_margin_longhand(lxb_css_memory_t *memory, const void *style, size_t index);

LXB_API lxb_status_t
lxb_css_property_margin_compose(lxb_css_memory_t *memory, const void *const *values, void **out);

LXB_API void *
lxb_css_property_padding_longhand(lxb_css_memory_t *memory, const void *style, size_t index);

LXB_API lxb_status_t
lxb_css_property_padding_compose(lxb_css_memory_t *memory, const void *const *values, void **out);

LXB_API void *
lxb_css_property_font_variant_ligatures_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_font_variant_ligatures_destroy(lxb_css_memory_t *memory,
                            void *style, bool self_destroy);

LXB_API lxb_status_t
lxb_css_property_font_variant_ligatures_serialize(const void *style,
                              lexbor_serialize_cb_f cb, void *ctx);

LXB_API void *
lxb_css_property_font_variant_numeric_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_font_variant_numeric_destroy(lxb_css_memory_t *memory,
                            void *style, bool self_destroy);

LXB_API lxb_status_t
lxb_css_property_font_variant_numeric_serialize(const void *style,
                              lexbor_serialize_cb_f cb, void *ctx);

LXB_API void *
lxb_css_property_font_variant_east_asian_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_font_variant_east_asian_destroy(lxb_css_memory_t *memory,
                            void *style, bool self_destroy);

LXB_API lxb_status_t
lxb_css_property_font_variant_east_asian_serialize(const void *style,
                              lexbor_serialize_cb_f cb, void *ctx);

LXB_API void *
lxb_css_property_font_variant_alternates_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_font_variant_alternates_destroy(lxb_css_memory_t *memory,
                            void *style, bool self_destroy);

LXB_API lxb_status_t
lxb_css_property_font_variant_alternates_serialize(const void *style,
                              lexbor_serialize_cb_f cb, void *ctx);

LXB_API void *
lxb_css_property_font_variant_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_font_variant_destroy(lxb_css_memory_t *memory,
                            void *style, bool self_destroy);

LXB_API lxb_status_t
lxb_css_property_font_variant_serialize(const void *style,
                              lexbor_serialize_cb_f cb, void *ctx);

LXB_API void *
lxb_css_property_font_variant_longhand(lxb_css_memory_t *memory, const void *style, size_t index);

LXB_API lxb_status_t
lxb_css_property_font_variant_compose(lxb_css_memory_t *memory, const void *const *values, void **out);

LXB_API void *
lxb_css_property_font_synthesis_longhand(lxb_css_memory_t *memory, const void *style, size_t index);

LXB_API lxb_status_t
lxb_css_property_font_synthesis_compose(lxb_css_memory_t *memory, const void *const *values, void **out);

LXB_API void *
lxb_css_property_font_synthesis_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_font_synthesis_destroy(lxb_css_memory_t *memory,
                                        void *style, bool self_destroy);

LXB_API lxb_status_t
lxb_css_property_font_synthesis_serialize(const void *style,
                                          lexbor_serialize_cb_f cb, void *ctx);

LXB_API void *
lxb_css_property_gap_longhand(lxb_css_memory_t *memory, const void *style, size_t index);

LXB_API lxb_status_t
lxb_css_property_gap_compose(lxb_css_memory_t *memory, const void *const *values, void **out);

LXB_API void *
lxb_css_property_row_gap_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_row_gap_destroy(lxb_css_memory_t *memory,
                                 void *style, bool self_destroy);

LXB_API lxb_status_t
lxb_css_property_row_gap_serialize(const void *style,
                                   lexbor_serialize_cb_f cb, void *ctx);

LXB_API void *
lxb_css_property_column_gap_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_column_gap_destroy(lxb_css_memory_t *memory,
                                    void *style, bool self_destroy);

LXB_API lxb_status_t
lxb_css_property_column_gap_serialize(const void *style,
                                      lexbor_serialize_cb_f cb, void *ctx);

LXB_API void *
lxb_css_property_gap_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_gap_destroy(lxb_css_memory_t *memory,
                             void *style, bool self_destroy);

LXB_API lxb_status_t
lxb_css_property_gap_serialize(const void *style,
                               lexbor_serialize_cb_f cb, void *ctx);

LXB_API void *
lxb_css_property_overflow_longhand(lxb_css_memory_t *memory, const void *style,
                                   size_t index);

LXB_API lxb_status_t
lxb_css_property_overflow_compose(lxb_css_memory_t *memory,
                                  const void *const *values, void **out);

LXB_API void *
lxb_css_property_overflow_x_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_overflow_x_destroy(lxb_css_memory_t *memory,
                                    void *style, bool self_destroy);

LXB_API lxb_status_t
lxb_css_property_overflow_x_serialize(const void *style,
                                      lexbor_serialize_cb_f cb, void *ctx);

/* Overflow-y. */

LXB_API void *
lxb_css_property_overflow_y_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_overflow_y_destroy(lxb_css_memory_t *memory,
                                    void *style, bool self_destroy);

LXB_API lxb_status_t
lxb_css_property_overflow_y_serialize(const void *style,
                                      lexbor_serialize_cb_f cb, void *ctx);

/* Overflow-block. */

LXB_API void *
lxb_css_property_overflow_block_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_overflow_block_destroy(lxb_css_memory_t *memory,
                                        void *style, bool self_destroy);

LXB_API lxb_status_t
lxb_css_property_overflow_block_serialize(const void *style,
                                          lexbor_serialize_cb_f cb, void *ctx);

/* Overflow-inline. */

LXB_API void *
lxb_css_property_overflow_inline_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_overflow_inline_destroy(lxb_css_memory_t *memory,
                                         void *style, bool self_destroy);

LXB_API lxb_status_t
lxb_css_property_overflow_inline_serialize(const void *style,
                                           lexbor_serialize_cb_f cb, void *ctx);

/* Text-overflow. */

LXB_API void *
lxb_css_property_text_overflow_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_text_overflow_destroy(lxb_css_memory_t *memory,
                                       void *style, bool self_destroy);

LXB_API lxb_status_t
lxb_css_property_text_overflow_serialize(const void *style,
                                         lexbor_serialize_cb_f cb, void *ctx);

/* Text-decoration-line. */

LXB_API void *
lxb_css_property_text_decoration_line_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_text_decoration_line_destroy(lxb_css_memory_t *memory,
                                              void *style, bool self_destroy);

LXB_API lxb_status_t
lxb_css_property_text_decoration_line_serialize(const void *style,
                                                lexbor_serialize_cb_f cb, void *ctx);

/* Text-decoration-style. */

LXB_API void *
lxb_css_property_text_decoration_style_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_text_decoration_style_destroy(lxb_css_memory_t *memory,
                                               void *style, bool self_destroy);

LXB_API lxb_status_t
lxb_css_property_text_decoration_style_serialize(const void *style,
                                                 lexbor_serialize_cb_f cb, void *ctx);

/* Text-decoration-color. */

LXB_API void *
lxb_css_property_text_decoration_color_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_text_decoration_color_destroy(lxb_css_memory_t *memory,
                                               void *style, bool self_destroy);

LXB_API lxb_status_t
lxb_css_property_text_decoration_color_serialize(const void *style,
                                                 lexbor_serialize_cb_f cb, void *ctx);

/* Fill. */

LXB_API void *
lxb_css_property_fill_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_fill_destroy(lxb_css_memory_t *memory,
                              void *style, bool self_destroy);

LXB_API lxb_status_t
lxb_css_property_fill_serialize(const void *style,
                                lexbor_serialize_cb_f cb, void *ctx);

/* Fill-opacity. */

LXB_API void *
lxb_css_property_fill_opacity_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_fill_opacity_destroy(lxb_css_memory_t *memory,
                                      void *style, bool self_destroy);

LXB_API lxb_status_t
lxb_css_property_fill_opacity_serialize(const void *style,
                                        lexbor_serialize_cb_f cb, void *ctx);

/* Stroke. */

LXB_API void *
lxb_css_property_stroke_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_stroke_destroy(lxb_css_memory_t *memory,
                                void *style, bool self_destroy);

LXB_API lxb_status_t
lxb_css_property_stroke_serialize(const void *style,
                                  lexbor_serialize_cb_f cb, void *ctx);

/* Stroke-opacity. */

LXB_API void *
lxb_css_property_stroke_opacity_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_stroke_opacity_destroy(lxb_css_memory_t *memory,
                                        void *style, bool self_destroy);

LXB_API lxb_status_t
lxb_css_property_stroke_opacity_serialize(const void *style,
                                          lexbor_serialize_cb_f cb, void *ctx);

/* Stop-color. */

LXB_API void *
lxb_css_property_stop_color_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_stop_color_destroy(lxb_css_memory_t *memory,
                                    void *style, bool self_destroy);

LXB_API lxb_status_t
lxb_css_property_stop_color_serialize(const void *style,
                                      lexbor_serialize_cb_f cb, void *ctx);

/* Stop-opacity. */

LXB_API void *
lxb_css_property_stop_opacity_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_stop_opacity_destroy(lxb_css_memory_t *memory,
                                      void *style, bool self_destroy);

LXB_API lxb_status_t
lxb_css_property_stop_opacity_serialize(const void *style,
                                        lexbor_serialize_cb_f cb, void *ctx);

/* Stroke-width. */

LXB_API void *
lxb_css_property_stroke_width_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_stroke_width_destroy(lxb_css_memory_t *memory,
                                      void *style, bool self_destroy);

LXB_API lxb_status_t
lxb_css_property_stroke_width_serialize(const void *style,
                                        lexbor_serialize_cb_f cb, void *ctx);

/* Stroke-miterlimit. */

LXB_API void *
lxb_css_property_stroke_miterlimit_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_stroke_miterlimit_destroy(lxb_css_memory_t *memory,
                                           void *style, bool self_destroy);

LXB_API lxb_status_t
lxb_css_property_stroke_miterlimit_serialize(const void *style,
                                             lexbor_serialize_cb_f cb, void *ctx);

/* Stroke-dasharray. */

LXB_API void *
lxb_css_property_stroke_dasharray_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_stroke_dasharray_destroy(lxb_css_memory_t *memory,
                                          void *style, bool self_destroy);

LXB_API lxb_status_t
lxb_css_property_stroke_dasharray_serialize(const void *style,
                                            lexbor_serialize_cb_f cb, void *ctx);

/* Color-scheme. */

LXB_API void *
lxb_css_property_color_scheme_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_color_scheme_destroy(lxb_css_memory_t *memory,
                                      void *style, bool self_destroy);

LXB_API lxb_status_t
lxb_css_property_color_scheme_serialize(const void *style,
                                        lexbor_serialize_cb_f cb, void *ctx);

/* List-style-type. */

LXB_API void *
lxb_css_property_list_style_type_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_list_style_type_destroy(lxb_css_memory_t *memory,
                                         void *style, bool self_destroy);

LXB_API lxb_status_t
lxb_css_property_list_style_type_serialize(const void *style,
                                           lexbor_serialize_cb_f cb, void *ctx);

/* Content. */

LXB_API void *
lxb_css_property_content_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_content_destroy(lxb_css_memory_t *memory,
                                 void *style, bool self_destroy);

LXB_API lxb_status_t
lxb_css_property_content_serialize(const void *style,
                                   lexbor_serialize_cb_f cb, void *ctx);

/* Counter-reset. */

LXB_API void *
lxb_css_property_counter_reset_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_counter_reset_destroy(lxb_css_memory_t *memory,
                                       void *style, bool self_destroy);

LXB_API lxb_status_t
lxb_css_property_counter_reset_serialize(const void *style,
                                         lexbor_serialize_cb_f cb, void *ctx);

/* Counter-increment. */

LXB_API void *
lxb_css_property_counter_increment_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_counter_increment_destroy(lxb_css_memory_t *memory,
                                           void *style, bool self_destroy);

LXB_API lxb_status_t
lxb_css_property_counter_increment_serialize(const void *style,
                                             lexbor_serialize_cb_f cb, void *ctx);

/* Counter-set. */

LXB_API void *
lxb_css_property_counter_set_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_counter_set_destroy(lxb_css_memory_t *memory,
                                     void *style, bool self_destroy);

LXB_API lxb_status_t
lxb_css_property_counter_set_serialize(const void *style,
                                       lexbor_serialize_cb_f cb, void *ctx);

/* Quotes. */

LXB_API void *
lxb_css_property_quotes_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_quotes_destroy(lxb_css_memory_t *memory,
                                void *style, bool self_destroy);

LXB_API lxb_status_t
lxb_css_property_quotes_serialize(const void *style,
                                  lexbor_serialize_cb_f cb, void *ctx);

/* Perspective-origin. */

LXB_API void *
lxb_css_property_perspective_origin_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_perspective_origin_destroy(lxb_css_memory_t *memory,
                                            void *style, bool self_destroy);

LXB_API lxb_status_t
lxb_css_property_perspective_origin_serialize(const void *style,
                                              lexbor_serialize_cb_f cb, void *ctx);

/* Background-position. */

LXB_API void *
lxb_css_property_background_position_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_background_position_destroy(lxb_css_memory_t *memory,
                                             void *style, bool self_destroy);

LXB_API lxb_status_t
lxb_css_property_background_position_serialize(const void *style,
                                               lexbor_serialize_cb_f cb, void *ctx);

/* Stroke-dashoffset. */

LXB_API void *
lxb_css_property_stroke_dashoffset_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_stroke_dashoffset_destroy(lxb_css_memory_t *memory,
                                           void *style, bool self_destroy);

LXB_API lxb_status_t
lxb_css_property_stroke_dashoffset_serialize(const void *style,
                                             lexbor_serialize_cb_f cb, void *ctx);

/* Text-decoration. */

LXB_API void *
lxb_css_property_text_decoration_thickness_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_text_decoration_thickness_destroy(lxb_css_memory_t *memory,
                                       void *style, bool self_destroy);

LXB_API lxb_status_t
lxb_css_property_text_decoration_thickness_serialize(const void *style,
                                         lexbor_serialize_cb_f cb, void *ctx);

LXB_API void *
lxb_css_property_text_underline_offset_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_text_underline_offset_destroy(lxb_css_memory_t *memory,
                                       void *style, bool self_destroy);

LXB_API lxb_status_t
lxb_css_property_text_underline_offset_serialize(const void *style,
                                         lexbor_serialize_cb_f cb, void *ctx);

LXB_API void *
lxb_css_property__webkit_text_fill_color_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property__webkit_text_fill_color_destroy(lxb_css_memory_t *memory,
                                       void *style, bool self_destroy);

LXB_API lxb_status_t
lxb_css_property__webkit_text_fill_color_serialize(const void *style,
                                         lexbor_serialize_cb_f cb, void *ctx);

LXB_API void *
lxb_css_property_text_decoration_create(lxb_css_memory_t *memory);

LXB_API void *
lxb_css_property_text_decoration_destroy(lxb_css_memory_t *memory,
                                         void *style, bool self_destroy);

LXB_API lxb_status_t
lxb_css_property_text_decoration_serialize(const void *style,
                                           lexbor_serialize_cb_f cb, void *ctx);

LXB_API void *
lxb_css_property_text_decoration_longhand(lxb_css_memory_t *memory, const void *style,
                                          size_t index);

LXB_API lxb_status_t
lxb_css_property_text_decoration_compose(lxb_css_memory_t *memory,
                                         const void *const *values, void **out);


#ifdef __cplusplus
} /* extern "C" */
#endif

#endif /* LXB_CSS_PROPERTY_H */
