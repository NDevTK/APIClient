/*
 * Copyright (C) 2022-2023 Alexander Borisov
 *
 * Author: Alexander Borisov <borisov@lexbor.com>
 */

#ifndef LXB_CSS_VALUE_H
#define LXB_CSS_VALUE_H

#ifdef __cplusplus
extern "C" {
#endif

#include "lexbor/css/base.h"
#include "lexbor/css/value/const.h"
#include "lexbor/css/unit/const.h"

typedef struct {
    double              num;
    bool                is_float;
}
lxb_css_value_number_t;

typedef struct {
    long num;
}
lxb_css_value_integer_t;

typedef lxb_css_value_number_t lxb_css_value_percentage_t;

typedef struct {
    double              num;
    bool                is_float;
    lxb_css_unit_t      unit;
}
lxb_css_value_length_t;

/* `type` is LXB_CSS_VALUE__MATH where the value is a math function (css-values-4 §10), whose calculation tree
   `u.math` is, typed in the <length-percentage> context and matching it; the tree lives in the declaration's
   memory. */
typedef struct {
    lxb_css_value_type_t type;

    union {
        lxb_css_value_length_t     length;
        lxb_css_value_percentage_t percentage;
        struct lxb_css_math_node   *math;
    } u;
}
lxb_css_value_length_percentage_t;

/* `<length-percentage> | <number>`: `type` names the member, LXB_CSS_VALUE__MATH for css-values-4 §10's math
   function `u.math` is, typed in the <length-percentage> context and matching either production; the tree lives
   in the declaration's memory. */
typedef struct {
    lxb_css_value_type_t type;

    union {
        lxb_css_value_number_t     number;
        lxb_css_value_length_t     length;
        lxb_css_value_percentage_t percentage;
        struct lxb_css_math_node   *math;
    } u;
}
lxb_css_value_number_length_percentage_t;

typedef struct {
    lxb_css_value_type_t type;

    union {
        lxb_css_value_number_t number;
        lxb_css_value_length_t length;
    } u;
}
lxb_css_value_number_length_t;

typedef struct {
    lxb_css_value_type_t type;

    union {
        lxb_css_value_number_t     number;
        lxb_css_value_percentage_t percentage;
    } u;
}
lxb_css_value_number_percentage_t;

/* `type` is LXB_CSS_VALUE__MATH where the value is a math function typed in the <number> context, whose tree
   `math` is and lives in the declaration's memory. */
typedef struct {
    lxb_css_value_type_t type;

    union {
        lxb_css_value_number_t   number;
        struct lxb_css_math_node *math;
    };
}
lxb_css_value_number_type_t;

/* `type` is LXB_CSS_VALUE__MATH where the value is a math function typed in the <integer> context (§10.9: it
   rounds as it resolves), whose tree `math` is and lives in the declaration's memory. */
typedef struct {
    lxb_css_value_type_t type;

    union {
        lxb_css_value_integer_t  integer;
        struct lxb_css_math_node *math;
    };
}
lxb_css_value_integer_type_t;

typedef struct {
    lxb_css_value_type_t       type;
    lxb_css_value_percentage_t percentage;
}
lxb_css_value_percentage_type_t;

/* `type` is LXB_CSS_VALUE__MATH where the value is a math function typed in the <length> context, whose tree
   `math` is and lives in the declaration's memory. */
typedef struct {
    lxb_css_value_type_t type;

    union {
        lxb_css_value_length_t   length;
        struct lxb_css_math_node *math;
    };
}
lxb_css_value_length_type_t;

typedef struct {
    lxb_css_value_type_t              type;
    lxb_css_value_length_percentage_t length;
}
lxb_css_value_length_percentage_type_t;

typedef struct {
    double               num;
    bool                 is_float;
    lxb_css_unit_angle_t unit;
}
lxb_css_value_angle_t;

typedef struct {
    lxb_css_value_type_t  type;
    lxb_css_value_angle_t angle;
}
lxb_css_value_angle_type_t;

typedef struct {
    lxb_css_value_type_t type;

    union {
        lxb_css_value_number_t number;
        lxb_css_value_angle_t  angle;
    } u;
}
lxb_css_value_hue_t;

typedef struct {
    uint8_t r;
    uint8_t g;
    uint8_t b;
    uint8_t a;
}
lxb_css_value_color_hex_rgba_t;

typedef enum {
    LXB_CSS_PROPERTY_COLOR_HEX_TYPE_3 = 0x00,
    LXB_CSS_PROPERTY_COLOR_HEX_TYPE_4,
    LXB_CSS_PROPERTY_COLOR_HEX_TYPE_6,
    LXB_CSS_PROPERTY_COLOR_HEX_TYPE_8
}
lxb_css_value_color_hex_type_t;

typedef struct {
    lxb_css_value_color_hex_rgba_t rgba;
    lxb_css_value_color_hex_type_t type;
}
lxb_css_value_color_hex_t;

typedef struct {
    /*
     * If R is <percent> when G and B should be <percent> to.
     * If R is <number> when G and B should be <number> to.
     * R, G, B can be NONE regardless of neighboring values.
     * 'A' can be <percentage> or <number> or NONE.
     */

    lxb_css_value_number_percentage_t r;
    lxb_css_value_number_percentage_t g;
    lxb_css_value_number_percentage_t b;
    lxb_css_value_number_percentage_t a;

    bool                              old;
}
lxb_css_value_color_rgba_t;

typedef struct {
    lxb_css_value_hue_t               h;
    lxb_css_value_percentage_type_t   s;
    lxb_css_value_percentage_type_t   l;
    lxb_css_value_number_percentage_t a;

    bool                              old;
}
lxb_css_value_color_hsla_t;

typedef struct {
    lxb_css_value_number_percentage_t l;
    lxb_css_value_number_percentage_t a;
    lxb_css_value_number_percentage_t b;
    lxb_css_value_number_percentage_t alpha;
}
lxb_css_value_color_lab_t;

typedef struct {
    lxb_css_value_number_percentage_t l;
    lxb_css_value_number_percentage_t c;
    lxb_css_value_hue_t               h;
    lxb_css_value_number_percentage_t a;
}
lxb_css_value_color_lch_t;

typedef struct lxb_css_value_color lxb_css_value_color_t;

/* CSS Color 4 §10.1's color(): its space (`xyz` held as `xyz-d65`, which it names), three components with a
   percentage already a hundredth of itself, and the alpha clamped to [0, 1] at parse time (§16.1.2). `none` has
   bit i set for a missing component i and bit 3 for a missing alpha, whose value is then 0. */
typedef struct {
    lxb_css_value_type_t space;
    double               c[3];
    double               alpha;
    unsigned             none;
}
lxb_css_value_color_function_t;

/* css-color-5 §7's light-dark(): the colour for a light and for a dark used colour scheme, each in mraw and owned
   by the colour that holds them (lxb_css_value_color_destroy, lxb_css_value_color_copy). */
typedef struct {
    lxb_css_value_color_t *light;
    lxb_css_value_color_t *dark;
}
lxb_css_value_color_light_dark_t;

/* One argument's percentage of a css-color-5 §3 color-mix(): `type` LXB_CSS_VALUE__UNDEF where omitted,
   LXB_CSS_VALUE__PERCENTAGE with `num` in [0, 100], or LXB_CSS_VALUE__MATH with `math`, a calculation tree of
   the <percentage> type in the declaration's mraw. */
typedef struct {
    lxb_css_value_type_t        type;
    double                      num;
    struct lxb_css_math_node    *math;
}
lxb_css_value_color_mix_percentage_t;

/* css-color-5 §3's color-mix(): CSS Color 4 §13.3's interpolation method (`space`, a colour-space keyword with
   `xyz` held as `xyz-d65`, LXB_CSS_VALUE__UNDEF where omitted; `hue`, §13.6's keyword or __UNDEF) and two
   colours in mraw, owned as light-dark()'s are, each with its percentage. */
typedef struct {
    lxb_css_value_type_t                 space;
    lxb_css_value_type_t                 hue;
    lxb_css_value_color_t                *color[2];
    lxb_css_value_color_mix_percentage_t pct[2];
}
lxb_css_value_color_mix_t;

/* css-counter-styles-3 §5 "Extending list-style-type, counter(), and counters()"' `<counter-style>`. `type` is a
   member of LXB_CSS_VALUE_SET_COUNTER_STYLE_NAME (§2.1 "Counter Style Names"' names, held lowercased),
   LXB_CSS_VALUE__CUSTOM_IDENT with `name` the ident's value, or LXB_CSS_VALUE_SYMBOLS for §4's symbols(): `system`
   (`symbolic` where omitted) and `length` strings in `symbols`. `name.data` and `symbols` are in mraw and owned by
   the value (lxb_css_value_counter_style_destroy). */
typedef struct {
    lxb_css_value_type_t type;
    lexbor_str_t         name;
    lxb_css_value_type_t system;
    lexbor_str_t         *symbols;
    size_t               length;
}
lxb_css_value_counter_style_t;

/* css-values-4 §8.3 "2D Positioning: the <position> type", one axis: `keyword` is LEFT, RIGHT or CENTER on the
   horizontal axis, TOP, BOTTOM or CENTER on the vertical one, or __UNDEF where the axis is an offset alone;
   `offset.type` is __UNDEF where the axis has no offset. A keyword with an offset is an offset from that edge. */
typedef struct {
    lxb_css_value_type_t              keyword;
    lxb_css_value_length_percentage_t offset;
}
lxb_css_value_position_axis_t;

/* A `<position>` split by axis, whatever order the author wrote: §8.3.2 serializes horizontal first. Neither axis
   is empty; §8.3.2's implied `center` fills the axis a one-component value leaves out. */
typedef struct {
    lxb_css_value_position_axis_t horizontal;
    lxb_css_value_position_axis_t vertical;
}
lxb_css_value_position_t;

struct lxb_css_value_color {
    lxb_css_value_type_t type;

    union {
        lxb_css_value_color_hex_t        hex;
        lxb_css_value_color_rgba_t       rgb;
        lxb_css_value_color_hsla_t       hsl;
        lxb_css_value_color_hsla_t       hwb;
        lxb_css_value_color_lab_t        lab;
        lxb_css_value_color_lch_t        lch;
        lxb_css_value_color_light_dark_t light_dark;
        lxb_css_value_color_function_t   function;
        lxb_css_value_color_mix_t        mix;
    } u;
};


/* The form a CSS number is written in: CSSOM's, which is what a page reads, or exact, which parses back to the
   number written and is the form of text the engine itself parses again. */
typedef enum {
    LXB_CSS_NUMBER_FORM_CSSOM = 0,
    LXB_CSS_NUMBER_FORM_EXACT
}
lxb_css_number_form_t;

/* A sink whose serialization writes its numbers in the exact form: a serializer handed lxb_css_number_exact_cb
   with one of these as its context writes every byte to `cb` and `ctx`. Every number writer asks its sink with
   lxb_css_number_form_of, so the form reaches the leaves without a parameter on each serializer. */
typedef struct {
    lexbor_serialize_cb_f cb;
    void                  *ctx;
}
lxb_css_number_exact_sink_t;

/* A CSS number (see value.c) in `form` into `buf` of `len` >= 32 bytes; answers its length. */
LXB_API size_t
lxb_css_value_number_to_data(double num, lxb_css_number_form_t form, lxb_char_t *buf, size_t len);

LXB_API lxb_status_t
lxb_css_number_exact_cb(const lxb_char_t *data, size_t len, void *ctx);

/* The form a number written to `cb` takes: exact for lxb_css_number_exact_cb, CSSOM's for any other sink. */
LXB_API lxb_css_number_form_t
lxb_css_number_form_of(lexbor_serialize_cb_f cb);

LXB_API const lxb_css_data_t *
lxb_css_value_by_id(uintptr_t id);

LXB_API lxb_css_value_type_t
lxb_css_value_by_name(const lxb_char_t *name, size_t length);

LXB_API lxb_status_t
lxb_css_value_serialize(lxb_css_value_type_t type,
                        lexbor_serialize_cb_f cb, void *ctx);

LXB_API lxb_status_t
lxb_css_value_percentage_sr(const lxb_css_value_percentage_t *percent,
                            lexbor_serialize_cb_f cb, void *ctx);

LXB_API lxb_status_t
lxb_css_value_length_sr(const lxb_css_value_length_t *len,
                        lexbor_serialize_cb_f cb, void *ctx);

LXB_API lxb_status_t
lxb_css_value_number_sr(const lxb_css_value_number_t *number,
                        lexbor_serialize_cb_f cb, void *ctx);

LXB_API lxb_status_t
lxb_css_value_integer_sr(const lxb_css_value_integer_t *integer,
                         lexbor_serialize_cb_f cb, void *ctx);

LXB_API lxb_status_t
lxb_css_value_length_percentage_sr(const lxb_css_value_length_percentage_t *lp,
                                   lexbor_serialize_cb_f cb, void *ctx);

LXB_API lxb_status_t
lxb_css_value_number_length_sr(const lxb_css_value_number_length_t *nl,
                               lexbor_serialize_cb_f cb, void *ctx);

LXB_API lxb_status_t
lxb_css_value_number_percentage_sr(const lxb_css_value_number_percentage_t *np,
                                   lexbor_serialize_cb_f cb, void *ctx);

LXB_API lxb_status_t
lxb_css_value_length_type_sr(const lxb_css_value_length_type_t *lt,
                             lexbor_serialize_cb_f cb, void *ctx);

LXB_API lxb_status_t
lxb_css_value_percentage_type_sr(const lxb_css_value_percentage_type_t *pt,
                                 lexbor_serialize_cb_f cb, void *ctx);

LXB_API lxb_status_t
lxb_css_value_number_type_sr(const lxb_css_value_number_type_t *num,
                             lexbor_serialize_cb_f cb, void *ctx);

LXB_API lxb_status_t
lxb_css_value_integer_type_sr(const lxb_css_value_integer_type_t *num,
                              lexbor_serialize_cb_f cb, void *ctx);

LXB_API lxb_status_t
lxb_css_value_length_percentage_type_sr(const lxb_css_value_length_percentage_type_t *lpt,
                                        lexbor_serialize_cb_f cb, void *ctx);

LXB_API lxb_status_t
lxb_css_value_number_length_percentage_type_sr(const lxb_css_value_number_length_percentage_t *nlp,
                                               lexbor_serialize_cb_f cb, void *ctx);

LXB_API lxb_status_t
lxb_css_value_angle_sr(const lxb_css_value_angle_t *angle,
                       lexbor_serialize_cb_f cb, void *ctx);

LXB_API lxb_status_t
lxb_css_value_hue_sr(const lxb_css_value_hue_t *hue,
                     lexbor_serialize_cb_f cb, void *ctx);

LXB_API lxb_status_t
lxb_css_value_color_serialize(const lxb_css_value_color_t *color,
                              lexbor_serialize_cb_f cb, void *ctx);

/* Frees the colours `color` owns (a light-dark()'s two, at any depth), not `color` itself. */
LXB_API void
lxb_css_value_color_destroy(lexbor_mraw_t *mraw, lxb_css_value_color_t *color);

/* `*dst` becomes a copy of `*src` that owns its own nested colours, allocated in `mraw`. */
LXB_API lxb_status_t
lxb_css_value_color_copy(lexbor_mraw_t *mraw, lxb_css_value_color_t *dst,
                         const lxb_css_value_color_t *src);

/* Is `type` one of css-counter-styles-3 §2.1's names this engine lowercases on parse? */
LXB_API bool
lxb_css_value_counter_style_name_is_predefined(lxb_css_value_type_t type);

/* CSSOM §6.7.2 for a `<counter-style>`: a name lowercased or by CSSOM §2.1 "Common Serializing Idioms"' serialize an
   identifier, a symbols() with its system unless `symbolic` and each string serialized as a string, as Chrome 155
   writes them. */
LXB_API lxb_status_t
lxb_css_value_counter_style_serialize(const lxb_css_value_counter_style_t *cs,
                                      lexbor_serialize_cb_f cb, void *ctx);

/* css-values-4 §8.3.2 "Serializing <position>": each axis's keyword then its offset, horizontal first, as Chrome
   155 writes a specified `<position>` and `<bg-position>` (`top` is `center top`, `top 20px left 10px` is
   `left 10px top 20px`). */
LXB_API lxb_status_t
lxb_css_value_position_sr(const lxb_css_value_position_t *pos,
                          lexbor_serialize_cb_f cb, void *ctx);

/* Frees what `cs` owns, not `cs` itself. */
LXB_API void
lxb_css_value_counter_style_destroy(lexbor_mraw_t *mraw, lxb_css_value_counter_style_t *cs);

#ifdef __cplusplus
} /* extern "C" */
#endif

#endif /* LXB_CSS_VALUE_H */
